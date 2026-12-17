use crate::{
    config::AppConfig,
    db::{begin_platform_tx, begin_tenant_tx},
};
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, Row, Transaction};
use std::time::Duration;
use uuid::Uuid;

pub fn compute_retry_delay_secs(attempts: i32) -> i64 {
    let shift = attempts.saturating_sub(1).clamp(0, 5) as u32;
    (15_i64 * (1_i64 << shift)).min(300)
}

pub async fn enqueue_job_tx(
    tx: &mut Transaction<'_, Postgres>,
    queue: &str,
    job_type: &str,
    tenant_id: Option<Uuid>,
    payload: Value,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO background_jobs (id, queue, job_type, tenant_id, payload, status, run_at, created_at)
        VALUES ($1, $2, $3, $4, $5, 'pending', NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(queue)
    .bind(job_type)
    .bind(tenant_id)
    .bind(payload)
    .execute(&mut **tx)
    .await?;
    Ok(id)
}

pub async fn enqueue_job_pool(
    pool: &PgPool,
    queue: &str,
    job_type: &str,
    tenant_id: Option<Uuid>,
    payload: Value,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO background_jobs (id, queue, job_type, tenant_id, payload, status, run_at, created_at)
        VALUES ($1, $2, $3, $4, $5, 'pending', NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(queue)
    .bind(job_type)
    .bind(tenant_id)
    .bind(payload)
    .execute(pool)
    .await?;
    Ok(id)
}

/// Starts a background PostgreSQL `SKIP LOCKED` job worker on Tokio runtime.
/// Processes `stock`, `money`, `email`, `notifications`, `booking`, `pos`, and `billing` queues.
pub fn spawn_queue_worker(pool: PgPool, config: AppConfig) {
    tokio::spawn(async move {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let mut tick_count: u64 = 0;
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            tick_count += 1;

            if let Err(err) = process_pending_batch(&pool, &config, &http).await {
                tracing::warn!(error = %err, "Queue worker batch failed");
            }

            if tick_count % 15 == 0 {
                // Reclaim crashed worker locks older than 5 minutes
                let _ = sqlx::query(
                    r#"
                    UPDATE background_jobs
                    SET status = 'pending', locked_at = NULL
                    WHERE status = 'processing' AND locked_at < NOW() - INTERVAL '5 minutes'
                    "#,
                )
                .execute(&pool)
                .await;

                // Expire unpaid QRIS upgrade invoices
                let _ = sqlx::query(
                    r#"
                    UPDATE subscription_upgrade_transactions
                    SET status = 'expired', updated_at = NOW()
                    WHERE status = 'pending_payment' AND expires_at < NOW()
                    "#,
                )
                .execute(&pool)
                .await;
            }
        }
    });
}

async fn process_pending_batch(
    pool: &PgPool,
    config: &AppConfig,
    http: &reqwest::Client,
) -> Result<(), String> {
    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
    let rows = sqlx::query(
        r#"
        SELECT id, queue, job_type, tenant_id, payload, attempts, max_attempts
        FROM background_jobs
        WHERE status = 'pending' AND run_at <= NOW()
        ORDER BY run_at ASC
        LIMIT 10
        FOR UPDATE SKIP LOCKED
        "#,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;

    if rows.is_empty() {
        tx.commit().await.map_err(|e| e.to_string())?;
        return Ok(());
    }

    for row in &rows {
        let jid: Uuid = row.try_get("id").map_err(|e| e.to_string())?;
        sqlx::query(
            "UPDATE background_jobs SET status = 'processing', locked_at = NOW(), attempts = attempts + 1 WHERE id = $1",
        )
        .bind(jid)
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;
    }
    tx.commit().await.map_err(|e| e.to_string())?;

    for row in rows {
        let jid: Uuid = row.try_get("id").unwrap_or_default();
        let job_type: String = row.try_get("job_type").unwrap_or_default();
        let tenant_id: Option<Uuid> = row.try_get("tenant_id").ok().flatten();
        let payload: Value = row.try_get("payload").unwrap_or_else(|_| json!({}));
        let attempts: i32 = row.try_get("attempts").unwrap_or(0) + 1;
        let max_attempts: i32 = row.try_get("max_attempts").unwrap_or(3);

        let res = execute_job(pool, config, http, &job_type, tenant_id, &payload).await;
        match res {
            Ok(_) => {
                let _ = sqlx::query(
                    "UPDATE background_jobs SET status = 'completed', completed_at = NOW(), locked_at = NULL, last_error = NULL WHERE id = $1",
                )
                .bind(jid)
                .execute(pool)
                .await;
            }
            Err(err) => {
                let next_status = if attempts >= max_attempts {
                    "dead"
                } else {
                    "pending"
                };
                let delay_secs = compute_retry_delay_secs(attempts);
                let _ = sqlx::query(
                    "UPDATE background_jobs SET status = $2, locked_at = NULL, last_error = $3, run_at = NOW() + make_interval(secs => $4) WHERE id = $1",
                )
                .bind(jid)
                .bind(next_status)
                .bind(&err)
                .bind(delay_secs as i32)
                .execute(pool)
                .await;
            }
        }
    }

    Ok(())
}

async fn insert_app_notification_tx(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
    notif_type: &str,
    title: &str,
    message: &str,
    severity: &str,
    data: &Value,
) -> Result<(), String> {
    sqlx::query(
        r#"
        INSERT INTO notifications (id, tenant_id, type, title, message, severity, data, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, NOW(), NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(tenant_id)
    .bind(notif_type)
    .bind(title)
    .bind(message)
    .bind(severity)
    .bind(data)
    .execute(&mut **tx)
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

async fn enqueue_owner_email_jobs(
    pool: &PgPool,
    tenant_id: Uuid,
    subject: &str,
    body_text: &str,
    template_key: &str,
) -> Result<(), String> {
    let mut tx = begin_platform_tx(pool)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let emails: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT DISTINCT u.email
        FROM tenant_memberships tm
        INNER JOIN users u ON u.id = tm.user_id
        WHERE tm.tenant_id = $1 AND tm.status = 'active' AND tm.role IN ('owner', 'admin') AND u.email IS NOT NULL AND u.email <> ''
        LIMIT 5
        "#,
    )
    .bind(tenant_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    tx.commit().await.map_err(|e| e.to_string())?;

    for email in emails {
        let _ = enqueue_job_pool(
            pool,
            "email",
            "notification.email",
            Some(tenant_id),
            json!({
                "recipient_email": email,
                "subject": subject,
                "body_text": body_text,
                "template_key": template_key,
            }),
        )
        .await;
    }
    Ok(())
}

async fn dispatch_email_job(
    pool: &PgPool,
    config: &AppConfig,
    http: &reqwest::Client,
    tenant_id: Option<Uuid>,
    payload: &Value,
) -> Result<(), String> {
    let recipient = payload["recipient_email"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.contains('@'))
        .ok_or_else(|| "Invalid recipient_email in email job payload".to_string())?;
    let subject = payload["subject"]
        .as_str()
        .unwrap_or("Notifikasi SeWaroeng");
    let body_text = payload["body_text"]
        .as_str()
        .unwrap_or("Ada pembaruan operasional di usaha Anda.");
    let template_key = payload["template_key"].as_str().unwrap_or("general");

    let outbox_id = Uuid::now_v7();
    let provider_label = if config.email_webhook_url.is_some() {
        "webhook"
    } else {
        "log"
    };

    sqlx::query(
        r#"
        INSERT INTO email_outbox (id, tenant_id, recipient_email, subject, body_text, template_key, status, provider, created_at)
        VALUES ($1, $2, $3, $4, $5, $6, 'queued', $7, NOW())
        "#,
    )
    .bind(outbox_id)
    .bind(tenant_id)
    .bind(recipient)
    .bind(subject)
    .bind(body_text)
    .bind(template_key)
    .bind(provider_label)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;

    if let Some(ref url) = config.email_webhook_url {
        let req_body = serde_json::to_string(&json!({
            "from": config.email_from,
            "to": [recipient],
            "subject": subject,
            "text": body_text,
            "template_key": template_key,
        }))
        .map_err(|e| e.to_string())?;

        let mut req = http
            .post(url)
            .header("Content-Type", "application/json")
            .body(req_body);
        if let Some(ref key) = config.email_api_key {
            req = req.header("Authorization", format!("Bearer {key}"));
        }

        match req.send().await {
            Ok(resp) if resp.status().is_success() => {
                let _ = sqlx::query(
                    "UPDATE email_outbox SET status = 'sent', sent_at = NOW() WHERE id = $1",
                )
                .bind(outbox_id)
                .execute(pool)
                .await;
                Ok(())
            }
            Ok(resp) => {
                let err = format!("Email webhook returned HTTP {}", resp.status());
                let _ = sqlx::query(
                    "UPDATE email_outbox SET status = 'failed', last_error = $2 WHERE id = $1",
                )
                .bind(outbox_id)
                .bind(&err)
                .execute(pool)
                .await;
                Err(err)
            }
            Err(e) => {
                let err = format!("Email webhook error: {e}");
                let _ = sqlx::query(
                    "UPDATE email_outbox SET status = 'failed', last_error = $2 WHERE id = $1",
                )
                .bind(outbox_id)
                .bind(&err)
                .execute(pool)
                .await;
                Err(err)
            }
        }
    } else {
        tracing::info!(
            to = %recipient,
            subject = %subject,
            template = %template_key,
            "Email notification logged in email_outbox (configure EMAIL_WEBHOOK_URL for live SMTP/API delivery)"
        );
        let _ =
            sqlx::query("UPDATE email_outbox SET status = 'logged', sent_at = NOW() WHERE id = $1")
                .bind(outbox_id)
                .execute(pool)
                .await;
        Ok(())
    }
}

async fn execute_job(
    pool: &PgPool,
    config: &AppConfig,
    http: &reqwest::Client,
    job_type: &str,
    tenant_id: Option<Uuid>,
    payload: &Value,
) -> Result<(), String> {
    match job_type {
        "notification.app" => {
            let Some(tid) = tenant_id else {
                return Ok(());
            };
            let n_type = payload["type"].as_str().unwrap_or("system");
            let title = payload["title"].as_str().unwrap_or("Notifikasi");
            let msg = payload["message"].as_str().unwrap_or("");
            let sev = payload["severity"].as_str().unwrap_or("info");
            let mut tx = begin_tenant_tx(pool, tid)
                .await
                .map_err(|e| format!("{e:?}"))?;
            insert_app_notification_tx(&mut tx, tid, n_type, title, msg, sev, payload).await?;
            tx.commit().await.map_err(|e| e.to_string())?;
            Ok(())
        }
        "notification.email" => dispatch_email_job(pool, config, http, tenant_id, payload).await,
        "pos.post_checkout" | "stock.post_deduction" => {
            let Some(tid) = tenant_id else {
                return Ok(());
            };
            let sale_id = payload["sale_id"]
                .as_str()
                .and_then(|s| Uuid::parse_str(s).ok());
            let mut tx = begin_tenant_tx(pool, tid)
                .await
                .map_err(|e| format!("{e:?}"))?;

            let low_rows = sqlx::query(
                r#"
                SELECT ii.id, ii.name, (il.on_hand - il.reserved)::FLOAT8 AS available, il.reorder_level::FLOAT8 AS reorder
                FROM inventory_item_locations il
                INNER JOIN inventory_items ii ON ii.id = il.inventory_item_id AND ii.tenant_id = il.tenant_id
                WHERE il.tenant_id = $1
                  AND ((il.reorder_level > 0 AND (il.on_hand - il.reserved) <= il.reorder_level)
                       OR (ii.allow_negative_stock = false AND (il.on_hand - il.reserved) <= 0))
                ORDER BY (il.on_hand - il.reserved) ASC
                LIMIT 10
                "#,
            )
            .bind(tid)
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;

            let mut alerted_lines = Vec::new();
            for lr in low_rows {
                let item_name: String = lr.try_get("name").unwrap_or_default();
                let available: f64 = lr.try_get("available").unwrap_or(0.0);
                let title = if available <= 0.0 {
                    format!("Stok Habis: {item_name}")
                } else {
                    format!("Stok Menipis: {item_name}")
                };

                // Deduplicate identical stock alerts within 6 hours
                let recent_exists: bool = sqlx::query_scalar(
                    r#"
                    SELECT EXISTS(
                        SELECT 1 FROM notifications
                        WHERE tenant_id = $1 AND type = 'low_stock' AND title = $2
                          AND created_at >= NOW() - INTERVAL '6 hours'
                    )
                    "#,
                )
                .bind(tid)
                .bind(&title)
                .fetch_one(&mut *tx)
                .await
                .unwrap_or(false);

                if !recent_exists {
                    let msg = format!(
                        "Sisa stok {item_name} saat ini {available:.0}. Segera lakukan pengadaan ulang."
                    );
                    let severity = if available <= 0.0 { "critical" } else { "high" };
                    insert_app_notification_tx(
                        &mut tx,
                        tid,
                        "low_stock",
                        &title,
                        &msg,
                        severity,
                        &json!({ "sale_id": sale_id, "available": available }),
                    )
                    .await?;
                    alerted_lines.push(format!("- {title} (sisa {available:.0})"));
                }
            }

            tx.commit().await.map_err(|e| e.to_string())?;

            if !alerted_lines.is_empty() {
                let summary = alerted_lines.join("\n");
                enqueue_owner_email_jobs(
                    pool,
                    tid,
                    "Peringatan Stok Menipis / Habis - SeWaroeng",
                    &format!("Daftar barang yang perlu segera di-restock:\n\n{summary}"),
                    "low_stock",
                )
                .await?;
            }
            Ok(())
        }
        "money.payment_settled" => {
            let Some(tid) = tenant_id else {
                return Ok(());
            };
            let amount = payload["amount_minor"].as_i64().unwrap_or(0);
            let method = payload["method"].as_str().unwrap_or("cash");
            let pay_ref = payload["payment_reference"].as_str().unwrap_or("PAY");
            let mut tx = begin_tenant_tx(pool, tid)
                .await
                .map_err(|e| format!("{e:?}"))?;
            insert_app_notification_tx(
                &mut tx,
                tid,
                "payment_settled",
                &format!("Pembayaran Lunas {pay_ref}"),
                &format!("Pembayaran sebesar Rp{amount} via {method} telah tercatat lunas."),
                "info",
                payload,
            )
            .await?;
            tx.commit().await.map_err(|e| e.to_string())?;

            enqueue_owner_email_jobs(
                pool,
                tid,
                &format!("Laporan Pembayaran Masuk {pay_ref}"),
                &format!(
                    "Transaksi {pay_ref} senilai Rp{amount} ({method}) telah berhasil dibukukan."
                ),
                "payment_settled",
            )
            .await?;
            Ok(())
        }
        "money.refund_processed" => {
            let Some(tid) = tenant_id else {
                return Ok(());
            };
            let amount = payload["amount_minor"].as_i64().unwrap_or(0);
            let rfd_ref = payload["refund_reference"].as_str().unwrap_or("RFD");
            let reason = payload["reason"].as_str().unwrap_or("-");
            let mut tx = begin_tenant_tx(pool, tid)
                .await
                .map_err(|e| format!("{e:?}"))?;
            insert_app_notification_tx(
                &mut tx,
                tid,
                "refund_processed",
                &format!("Refund Diproses {rfd_ref}"),
                &format!("Refund senilai Rp{amount} diproses. Alasan: {reason}"),
                "high",
                payload,
            )
            .await?;
            tx.commit().await.map_err(|e| e.to_string())?;

            enqueue_owner_email_jobs(
                pool,
                tid,
                &format!("Peringatan Refund {rfd_ref}"),
                &format!("Telah diproses refund sebesar Rp{amount}.\nAlasan: {reason}"),
                "refund_processed",
            )
            .await?;
            Ok(())
        }
        "booking.created" => {
            let Some(tid) = tenant_id else {
                return Ok(());
            };
            let code = payload["booking_code"].as_str().unwrap_or("BKG");
            let cust = payload["customer_name"].as_str().unwrap_or("Tamu");
            let contact = payload["customer_contact"].as_str().unwrap_or("");
            let party_size = payload["party_size"].as_i64().unwrap_or(2);
            let mut tx = begin_tenant_tx(pool, tid)
                .await
                .map_err(|e| format!("{e:?}"))?;
            insert_app_notification_tx(
                &mut tx,
                tid,
                "booking_created",
                &format!("Reservasi Baru {code}"),
                &format!("Reservasi a.n. {cust} ({party_size} tamu) telah masuk antrean."),
                "info",
                payload,
            )
            .await?;
            tx.commit().await.map_err(|e| e.to_string())?;

            if contact.contains('@') {
                let _ = enqueue_job_pool(
                    pool,
                    "email",
                    "notification.email",
                    Some(tid),
                    json!({
                        "recipient_email": contact,
                        "subject": format!("Konfirmasi Reservasi {code}"),
                        "body_text": format!("Halo {cust}, reservasi meja Anda ({code}, {party_size} tamu) telah dikonfirmasi."),
                        "template_key": "booking_confirmation",
                    }),
                )
                .await;
            }
            enqueue_owner_email_jobs(
                pool,
                tid,
                &format!("Reservasi Baru {code} - {cust}"),
                &format!("Reservasi baru {code} atas nama {cust} untuk {party_size} orang."),
                "booking_created",
            )
            .await?;
            Ok(())
        }
        "subscription.upgrade_confirmed" | "money.upgrade_confirmed" => {
            let Some(tid) = tenant_id else {
                return Ok(());
            };
            let ref_code = payload["reference_code"].as_str().unwrap_or("UPG");
            let total = payload["total_amount_minor"].as_i64().unwrap_or(0);
            let mut tx = begin_tenant_tx(pool, tid)
                .await
                .map_err(|e| format!("{e:?}"))?;
            insert_app_notification_tx(
                &mut tx,
                tid,
                "subscription_upgrade_confirmed",
                &format!("Konfirmasi Upgrade {ref_code}"),
                "Pembayaran QRIS Dinamis telah dikonfirmasi dan sedang menunggu verifikasi mutasi oleh Admin.",
                "info",
                payload,
            )
            .await?;
            tx.commit().await.map_err(|e| e.to_string())?;

            enqueue_owner_email_jobs(
                pool,
                tid,
                &format!("Konfirmasi Pembayaran Upgrade {ref_code}"),
                &format!("Konfirmasi pembayaran QRIS Dinamis {ref_code} (Rp{total}) sudah diterima dan sedang diperiksa Superadmin."),
                "upgrade_confirmed",
            )
            .await?;
            Ok(())
        }
        "money.upgrade_verified" => {
            let Some(tid) = tenant_id else {
                return Ok(());
            };
            let ref_code = payload["reference_code"].as_str().unwrap_or("UPG");
            let plan_name = payload["plan_name"].as_str().unwrap_or("Paket Baru");
            let status = payload["status"].as_str().unwrap_or("verified_paid");
            let (title, msg, sev) = match status {
                "verified_paid" => (
                    format!("Upgrade Aktif: {plan_name}"),
                    format!("Pembayaran {ref_code} telah terverifikasi. Paket {plan_name} kini aktif."),
                    "info",
                ),
                "paid_unreconciled" => (
                    format!("Pembayaran Dicatat (Belum Sinkron): {ref_code}"),
                    format!("Dana untuk {ref_code} ditandai terbayar sambil menunggu sinkronisasi mutasi akhir."),
                    "high",
                ),
                _ => (
                    format!("Upgrade Ditolak: {ref_code}"),
                    format!("Permintaan upgrade {ref_code} tidak dapat diverifikasi."),
                    "high",
                ),
            };
            let mut tx = begin_tenant_tx(pool, tid)
                .await
                .map_err(|e| format!("{e:?}"))?;
            insert_app_notification_tx(
                &mut tx,
                tid,
                "subscription_upgrade_status",
                &title,
                &msg,
                sev,
                payload,
            )
            .await?;
            tx.commit().await.map_err(|e| e.to_string())?;

            enqueue_owner_email_jobs(pool, tid, &title, &msg, "upgrade_verified").await?;
            Ok(())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_retry_delay_secs_uses_capped_exponential_backoff() {
        assert_eq!(compute_retry_delay_secs(1), 15);
        assert_eq!(compute_retry_delay_secs(2), 30);
        assert_eq!(compute_retry_delay_secs(3), 60);
        assert_eq!(compute_retry_delay_secs(4), 120);
        assert_eq!(compute_retry_delay_secs(5), 240);
        assert_eq!(compute_retry_delay_secs(6), 300);
        assert_eq!(compute_retry_delay_secs(9), 300);
    }
}

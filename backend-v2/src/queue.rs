use crate::db::begin_tenant_tx;
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, Row, Transaction};
use std::time::Duration;
use uuid::Uuid;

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
pub fn spawn_queue_worker(pool: PgPool) {
    tokio::spawn(async move {
        let mut tick_count: u64 = 0;
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            tick_count += 1;

            if let Err(err) = process_pending_batch(&pool).await {
                tracing::warn!(error = %err, "Queue worker batch failed");
            }

            if tick_count % 15 == 0 {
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

async fn process_pending_batch(pool: &PgPool) -> Result<(), String> {
    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
    let rows = sqlx::query(
        r#"
        SELECT id, queue, job_type, tenant_id, payload, attempts, max_attempts
        FROM background_jobs
        WHERE status = 'pending' AND run_at <= NOW()
        ORDER BY run_at ASC
        LIMIT 5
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

        let res = execute_job(pool, &job_type, tenant_id, &payload).await;
        match res {
            Ok(_) => {
                let _ = sqlx::query(
                    "UPDATE background_jobs SET status = 'completed', completed_at = NOW(), last_error = NULL WHERE id = $1",
                )
                .bind(jid)
                .execute(pool)
                .await;
            }
            Err(err) => {
                let next_status = if attempts >= max_attempts {
                    "failed"
                } else {
                    "pending"
                };
                let _ = sqlx::query(
                    "UPDATE background_jobs SET status = $2, last_error = $3, run_at = NOW() + INTERVAL '15 seconds' WHERE id = $1",
                )
                .bind(jid)
                .bind(next_status)
                .bind(&err)
                .execute(pool)
                .await;
            }
        }
    }

    Ok(())
}

async fn execute_job(
    pool: &PgPool,
    job_type: &str,
    tenant_id: Option<Uuid>,
    payload: &Value,
) -> Result<(), String> {
    match job_type {
        "pos.post_checkout" => {
            let Some(tid) = tenant_id else {
                return Ok(());
            };
            let sale_id = payload["sale_id"]
                .as_str()
                .and_then(|s| Uuid::parse_str(s).ok());
            let mut tx = begin_tenant_tx(pool, tid)
                .await
                .map_err(|e| format!("{e:?}"))?;

            // Notify on low stock items
            let low_rows = sqlx::query(
                r#"
                SELECT ii.id, ii.name, (il.on_hand - il.reserved)::FLOAT8 AS available, il.reorder_level::FLOAT8 AS reorder
                FROM inventory_item_locations il
                INNER JOIN inventory_items ii ON ii.id = il.inventory_item_id AND ii.tenant_id = il.tenant_id
                WHERE il.tenant_id = $1 AND il.reorder_level > 0 AND (il.on_hand - il.reserved) <= il.reorder_level
                LIMIT 5
                "#,
            )
            .bind(tid)
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;

            for lr in low_rows {
                let item_name: String = lr.try_get("name").unwrap_or_default();
                let available: f64 = lr.try_get("available").unwrap_or(0.0);
                let _ = sqlx::query(
                    r#"
                    INSERT INTO notifications (id, tenant_id, type, title, message, severity, data, created_at, updated_at)
                    VALUES ($1, $2, 'low_stock', $3, $4, 'high', $5, NOW(), NOW())
                    "#,
                )
                .bind(Uuid::now_v7())
                .bind(tid)
                .bind(format!("Stok Menipis: {item_name}"))
                .bind(format!("Sisa stok {item_name} saat ini {available:.0}. Segera lakukan pengadaan ulang."))
                .bind(json!({ "sale_id": sale_id, "available": available }))
                .execute(&mut *tx)
                .await;
            }

            tx.commit().await.map_err(|e| e.to_string())?;
            Ok(())
        }
        "booking.created" => {
            let Some(tid) = tenant_id else {
                return Ok(());
            };
            let code = payload["booking_code"].as_str().unwrap_or("BKG");
            let cust = payload["customer_name"].as_str().unwrap_or("Tamu");
            let mut tx = begin_tenant_tx(pool, tid)
                .await
                .map_err(|e| format!("{e:?}"))?;
            let _ = sqlx::query(
                r#"
                INSERT INTO notifications (id, tenant_id, type, title, message, severity, data, created_at, updated_at)
                VALUES ($1, $2, 'booking_created', $3, $4, 'info', $5, NOW(), NOW())
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(tid)
            .bind(format!("Reservasi Baru {code}"))
            .bind(format!("Reservasi atas nama {cust} telah masuk antrean."))
            .bind(payload.clone())
            .execute(&mut *tx)
            .await;
            tx.commit().await.map_err(|e| e.to_string())?;
            Ok(())
        }
        "subscription.upgrade_confirmed" => {
            let Some(tid) = tenant_id else {
                return Ok(());
            };
            let ref_code = payload["reference_code"].as_str().unwrap_or("UPG");
            let mut tx = begin_tenant_tx(pool, tid)
                .await
                .map_err(|e| format!("{e:?}"))?;
            let _ = sqlx::query(
                r#"
                INSERT INTO notifications (id, tenant_id, type, title, message, severity, data, created_at, updated_at)
                VALUES ($1, $2, 'subscription_upgrade_confirmed', $3, $4, 'info', $5, NOW(), NOW())
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(tid)
            .bind(format!("Konfirmasi Upgrade {ref_code}"))
            .bind("Pembayaran QRIS Dinamis telah dikonfirmasi dan sedang menunggu verifikasi mutasi oleh Admin.")
            .bind(payload.clone())
            .execute(&mut *tx)
            .await;
            tx.commit().await.map_err(|e| e.to_string())?;
            Ok(())
        }
        _ => Ok(()),
    }
}

<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        if (!Schema::hasColumn('sales', 'queue_number')) {
            Schema::table('sales', function (Blueprint $table) {
                $table->string('queue_number', 20)->nullable();
            });
        }

        if (!Schema::hasTable('background_jobs')) {
            Schema::create('background_jobs', function (Blueprint $table) {
                $table->uuid('id')->primary();
                $table->string('queue', 50)->default('default');
                $table->string('job_type', 100);
                $table->foreignUuid('tenant_id')->nullable()->constrained('tenants')->cascadeOnDelete();
                $table->jsonb('payload')->default('{}');
                $table->string('status', 20)->default('pending');
                $table->integer('attempts')->default(0);
                $table->integer('max_attempts')->default(3);
                $table->text('last_error')->nullable();
                $table->timestampTz('run_at')->useCurrent();
                $table->timestampTz('locked_at')->nullable();
                $table->timestampTz('completed_at')->nullable();
                $table->timestampTz('created_at')->useCurrent();

                $table->index(['status', 'queue', 'run_at'], 'idx_background_jobs_pending');
            });
        }

        if (!Schema::hasTable('platform_settings')) {
            Schema::create('platform_settings', function (Blueprint $table) {
                $table->string('key', 100)->primary();
                $table->jsonb('value')->default('{}');
                $table->foreignUuid('updated_by')->nullable()->constrained('users')->nullOnDelete();
                $table->timestampTz('updated_at')->useCurrent();
            });
        }

        if (!Schema::hasTable('subscription_upgrade_transactions')) {
            Schema::create('subscription_upgrade_transactions', function (Blueprint $table) {
                $table->uuid('id')->primary();
                $table->string('reference_code', 50)->unique();
                $table->foreignUuid('tenant_id')->constrained('tenants')->cascadeOnDelete();
                $table->foreignUuid('requested_by_user_id')->constrained('users')->cascadeOnDelete();
                $table->foreignUuid('target_plan_id')->constrained('subscription_plans')->restrictOnDelete();
                $table->bigInteger('base_amount_minor');
                $table->integer('unique_code');
                $table->bigInteger('total_amount_minor');
                $table->text('static_qris_snapshot');
                $table->text('dynamic_qris_payload');
                $table->text('qr_png_base64')->nullable();
                $table->string('status', 30)->default('pending_payment');
                $table->string('sender_name', 120)->nullable();
                $table->text('payment_proof_note')->nullable();
                $table->timestampTz('user_confirmed_at')->nullable();
                $table->foreignUuid('verified_by')->nullable()->constrained('users')->nullOnDelete();
                $table->timestampTz('verified_at')->nullable();
                $table->text('admin_notes')->nullable();
                $table->timestampTz('expires_at');
                $table->timestamps();

                $table->index(['tenant_id', 'created_at'], 'idx_sub_upgrade_tx_tenant');
                $table->index(['status', 'created_at'], 'idx_sub_upgrade_tx_status');
            });
        }

        if (!Schema::hasTable('email_outbox')) {
            Schema::create('email_outbox', function (Blueprint $table) {
                $table->uuid('id')->primary();
                $table->foreignUuid('tenant_id')->nullable()->constrained('tenants')->cascadeOnDelete();
                $table->string('recipient_email', 255);
                $table->string('subject', 255);
                $table->text('body_text');
                $table->string('template_key', 80)->default('general');
                $table->string('status', 32)->default('queued');
                $table->string('provider', 60)->default('log');
                $table->text('last_error')->nullable();
                $table->timestampTz('sent_at')->nullable();
                $table->timestampTz('created_at')->useCurrent();

                $table->index(['status', 'created_at'], 'idx_email_outbox_status_created');
            });
        }
    }

    public function down(): void
    {
        Schema::dropIfExists('email_outbox');
        Schema::dropIfExists('subscription_upgrade_transactions');
        Schema::dropIfExists('platform_settings');
        Schema::dropIfExists('background_jobs');
        if (Schema::hasColumn('sales', 'queue_number')) {
            Schema::table('sales', function (Blueprint $table) {
                $table->dropColumn('queue_number');
            });
        }
    }
};

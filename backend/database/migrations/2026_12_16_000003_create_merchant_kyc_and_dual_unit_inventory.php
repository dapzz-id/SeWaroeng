<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::table('inventory_items', function (Blueprint $table) {
            if (!Schema::hasColumn('inventory_items', 'bulk_unit')) {
                $table->string('bulk_unit', 30)->nullable();
            }
            if (!Schema::hasColumn('inventory_items', 'retail_conversion')) {
                $table->decimal('retail_conversion', 15, 4)->default(1);
            }
        });

        if (!Schema::hasTable('merchant_verification_submissions')) {
            Schema::create('merchant_verification_submissions', function (Blueprint $table) {
                $table->uuid('id')->primary();
                $table->foreignUuid('tenant_id')->unique()->constrained('tenants')->cascadeOnDelete();
                $table->foreignUuid('submitted_by_user_id')->constrained('users')->cascadeOnDelete();
                $table->string('business_type', 40);
                $table->string('owner_full_name', 160);
                $table->text('nik_encrypted');
                $table->string('nik_masked', 24);
                $table->string('nik_blind_hash', 64);
                $table->string('nib', 30)->nullable();
                $table->text('full_address');
                $table->text('business_description');
                $table->jsonb('location_photos')->default('[]');
                $table->text('qris_static_image')->nullable();
                $table->boolean('pdp_consent_accepted')->default(false);
                $table->string('pdp_consent_version', 50);
                $table->timestampTz('pdp_consent_at');
                $table->string('pdp_consent_ip', 64)->nullable();
                $table->text('pdp_consent_user_agent')->nullable();
                $table->string('verification_status', 32)->default('pending_verification');
                $table->foreignUuid('reviewed_by')->nullable()->constrained('users')->nullOnDelete();
                $table->timestampTz('reviewed_at')->nullable();
                $table->text('rejection_reason')->nullable();
                $table->text('admin_notes')->nullable();
                $table->timestamps();

                $table->index(['verification_status', 'created_at'], 'idx_merchant_verif_status');
            });
        }
    }

    public function down(): void
    {
        Schema::dropIfExists('merchant_verification_submissions');
        Schema::table('inventory_items', function (Blueprint $table) {
            foreach (['bulk_unit', 'retail_conversion'] as $col) {
                if (Schema::hasColumn('inventory_items', $col)) {
                    $table->dropColumn($col);
                }
            }
        });
    }
};

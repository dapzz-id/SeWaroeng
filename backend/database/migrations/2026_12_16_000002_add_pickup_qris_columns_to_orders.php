<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::table('orders', function (Blueprint $table) {
            if (!Schema::hasColumn('orders', 'payment_method')) {
                $table->string('payment_method', 20)->default('cod');
            }
            if (!Schema::hasColumn('orders', 'payment_status')) {
                $table->string('payment_status', 30)->default('unpaid');
            }
            if (!Schema::hasColumn('orders', 'pickup_code')) {
                $table->string('pickup_code', 40)->nullable();
            }
            if (!Schema::hasColumn('orders', 'pickup_qr_png_base64')) {
                $table->text('pickup_qr_png_base64')->nullable();
            }
            if (!Schema::hasColumn('orders', 'dynamic_qris_payload')) {
                $table->text('dynamic_qris_payload')->nullable();
            }
            if (!Schema::hasColumn('orders', 'payment_qr_png_base64')) {
                $table->text('payment_qr_png_base64')->nullable();
            }
            if (!Schema::hasColumn('orders', 'paid_at')) {
                $table->timestampTz('paid_at')->nullable();
            }
            if (!Schema::hasColumn('orders', 'completed_at')) {
                $table->timestampTz('completed_at')->nullable();
            }
        });

        DB::statement('CREATE UNIQUE INDEX IF NOT EXISTS idx_orders_pickup_code_unique ON orders(pickup_code) WHERE pickup_code IS NOT NULL');
    }

    public function down(): void
    {
        DB::statement('DROP INDEX IF EXISTS idx_orders_pickup_code_unique');
        Schema::table('orders', function (Blueprint $table) {
            foreach ([
                'payment_method',
                'payment_status',
                'pickup_code',
                'pickup_qr_png_base64',
                'dynamic_qris_payload',
                'payment_qr_png_base64',
                'paid_at',
                'completed_at',
            ] as $col) {
                if (Schema::hasColumn('orders', $col)) {
                    $table->dropColumn($col);
                }
            }
        });
    }
};

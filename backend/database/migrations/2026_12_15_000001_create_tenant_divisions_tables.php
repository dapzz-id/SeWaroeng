<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        // Idempotent: backend-v2 (Rust) may already bootstrap these tables on startup.
        if (!Schema::hasTable('tenant_divisions')) {
        Schema::create('tenant_divisions', function (Blueprint $table) {
            $table->uuid('id')->primary();
            $table->foreignUuid('tenant_id')->constrained('tenants')->cascadeOnDelete();
            $table->string('name', 100);
            $table->string('slug', 100);
            $table->text('description')->nullable();
            $table->jsonb('permissions')->default(json_encode([]));
            $table->boolean('is_default')->default(false);
            $table->timestamps();

            $table->unique(['tenant_id', 'slug'], 'uq_tenant_divisions_slug');
            $table->index('tenant_id', 'idx_tenant_divisions_tenant');
        });
        }

        if (!Schema::hasTable('membership_divisions')) {
        Schema::create('membership_divisions', function (Blueprint $table) {
            $table->foreignUuid('membership_id')->constrained('user_tenant_memberships')->cascadeOnDelete();
            $table->foreignUuid('division_id')->constrained('tenant_divisions')->cascadeOnDelete();
            $table->timestampTz('created_at')->useCurrent();

            $table->primary(['membership_id', 'division_id']);
            $table->index('division_id', 'idx_membership_divisions_div');
        });
        }

        if (DB::getDriverName() === 'pgsql') {
            DB::statement('DROP POLICY IF EXISTS outlets_tenant_isolation_policy ON outlets;');
            DB::statement("
                CREATE POLICY outlets_tenant_isolation_policy ON outlets
                    FOR ALL
                    USING (
                        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
                        OR NULLIF(current_setting('app.is_platform_context', true), '') = 'true'
                    )
                    WITH CHECK (
                        tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
                        OR NULLIF(current_setting('app.is_platform_context', true), '') = 'true'
                    );
            ");
        }
    }

    public function down(): void
    {
        Schema::dropIfExists('membership_divisions');
        Schema::dropIfExists('tenant_divisions');
    }
};

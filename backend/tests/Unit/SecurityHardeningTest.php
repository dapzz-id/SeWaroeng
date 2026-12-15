<?php

namespace Tests\Unit;

use App\Http\Middleware\SecurityHeaders;
use Illuminate\Http\Request;
use Illuminate\Http\Response;
use Illuminate\Support\Facades\Hash;
use Illuminate\Support\Facades\RateLimiter;
use Tests\TestCase;

class SecurityHardeningTest extends TestCase
{
    public function test_default_password_hashing_uses_argon2id(): void
    {
        $hash = Hash::make('Str0ngP@ssword!');

        $this->assertStringStartsWith('$argon2id$', $hash);
        $this->assertSame('argon2id', Hash::info($hash)['algoName']);
        $this->assertTrue(Hash::check('Str0ngP@ssword!', $hash));
        $this->assertFalse(Hash::check('WrongPassword1!', $hash));
    }

    public function test_legacy_bcrypt_hash_triggers_rehash_to_argon2id(): void
    {
        $legacyBcrypt = Hash::driver('bcrypt')->make('Str0ngP@ssword!');

        $this->assertTrue(Hash::driver('bcrypt')->check('Str0ngP@ssword!', $legacyBcrypt));
        $this->assertTrue(Hash::needsRehash($legacyBcrypt));

        $upgraded = Hash::make('Str0ngP@ssword!');
        $this->assertStringStartsWith('$argon2id$', $upgraded);
        $this->assertFalse(Hash::needsRehash($upgraded));
    }

    public function test_sanctum_token_expiration_and_prefix_are_enforced(): void
    {
        $this->assertSame(1440, config('sanctum.expiration'));
        $this->assertSame('swr_', config('sanctum.token_prefix'));
    }

    public function test_security_headers_middleware_hardens_api_and_https_responses(): void
    {
        $middleware = new SecurityHeaders;
        $request = Request::create('https://api.sewaroeng.test/api/v1/health', 'GET');

        $response = $middleware->handle($request, function () {
            $res = new Response('ok', 200);
            $res->headers->set('X-Powered-By', 'PHP/8.3');

            return $res;
        });

        $this->assertSame('nosniff', $response->headers->get('X-Content-Type-Options'));
        $this->assertSame('DENY', $response->headers->get('X-Frame-Options'));
        $this->assertSame('strict-origin-when-cross-origin', $response->headers->get('Referrer-Policy'));
        $this->assertSame('same-origin', $response->headers->get('Cross-Origin-Opener-Policy'));
        $this->assertSame('same-site', $response->headers->get('Cross-Origin-Resource-Policy'));
        $this->assertStringContainsString("default-src 'none'", (string) $response->headers->get('Content-Security-Policy'));
        $this->assertStringContainsString('no-store', (string) $response->headers->get('Cache-Control'));
        $this->assertSame('max-age=31536000; includeSubDomains', $response->headers->get('Strict-Transport-Security'));
        $this->assertNull($response->headers->get('X-Powered-By'));
    }

    public function test_named_rate_limiters_are_registered(): void
    {
        $this->assertNotNull(RateLimiter::limiter('api'));
        $this->assertNotNull(RateLimiter::limiter('auth-register'));
        $this->assertNotNull(RateLimiter::limiter('auth-login'));
    }
}

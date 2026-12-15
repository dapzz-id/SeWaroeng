<!DOCTYPE html>
<html lang="{{ str_replace('_', '-', app()->getLocale()) }}">
    <head>
        <meta charset="utf-8">
        <meta name="viewport" content="width=device-width, initial-scale=1">
        <title>{{ config('app.name', 'SeWaroeng') }}</title>
        <link rel="preconnect" href="https://fonts.googleapis.com">
        <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
        <link href="https://fonts.googleapis.com/css2?family=Plus+Jakarta+Sans:wght@400;500;600;700;800&display=swap" rel="stylesheet">
        @if (file_exists(public_path('build/manifest.json')) || file_exists(public_path('hot')))
            @vite(['resources/css/app.css', 'resources/js/app.js'])
        @else
            <link href="https://cdn.jsdelivr.net/npm/bootstrap@5.3.3/dist/css/bootstrap.min.css" rel="stylesheet">
            <script src="https://cdn.jsdelivr.net/npm/bootstrap@5.3.3/dist/js/bootstrap.bundle.min.js" defer></script>
        @endif
    </head>
    <body class="bg-light text-dark min-vh-100 d-flex flex-column justify-content-center py-5">
        <div class="container">
            <div class="row justify-content-center">
                <div class="col-lg-8">
                    <div class="card border-0 shadow-sm rounded-4 overflow-hidden">
                        <div class="card-body p-4 p-md-5">
                            <div class="d-flex align-items-center justify-content-between mb-4">
                                <span class="badge bg-primary-subtle text-primary px-3 py-2 rounded-pill fw-semibold">
                                    SeWaroeng API &amp; Portal
                                </span>
                                @if (Route::has('login'))
                                    <div class="d-flex gap-2">
                                        @auth
                                            <a href="{{ url('/dashboard') }}" class="btn btn-outline-primary btn-sm rounded-3">Dashboard</a>
                                        @else
                                            <a href="{{ route('login') }}" class="btn btn-outline-secondary btn-sm rounded-3">Masuk</a>
                                            @if (Route::has('register'))
                                                <a href="{{ route('register') }}" class="btn btn-primary btn-sm rounded-3">Daftar</a>
                                            @endif
                                        @endauth
                                    </div>
                                @endif
                            </div>

                            <h1 class="h3 fw-bold mb-2">Selamat datang di SeWaroeng</h1>
                            <p class="text-secondary mb-4">
                                Platform kasir, stok barang inti &amp; eceran, stock opname, dan pembukuan untuk semua jenis usaha — dari warung, toko bangunan, toko kelontong, hingga restoran.
                            </p>

                            <div class="row g-3">
                                <div class="col-md-6">
                                    <div class="p-3 bg-light rounded-3 border h-100">
                                        <h2 class="h6 fw-bold mb-1">API v1 Aktif</h2>
                                        <p class="small text-secondary mb-0">
                                            Endpoint siap digunakan oleh aplikasi Web, Android, dan Desktop.
                                        </p>
                                    </div>
                                </div>
                                <div class="col-md-6">
                                    <div class="p-3 bg-light rounded-3 border h-100">
                                        <h2 class="h6 fw-bold mb-1">Fleksibel Semua Usaha</h2>
                                        <p class="small text-secondary mb-0">
                                            Aktifkan hanya fitur yang dibutuhkan toko Anda langsung dari Pengaturan Bisnis.
                                        </p>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </body>
</html>

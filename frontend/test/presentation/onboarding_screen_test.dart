import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:frontend/core/api/api_client.dart';
import 'package:frontend/core/auth/token_storage.dart';
import 'package:frontend/core/tenant/tenant_service.dart';
import 'package:frontend/core/upload/image_picker_helper.dart';
import 'package:frontend/presentation/tenant/onboarding_screen.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

// Valid 1x1 transparent PNG data URL for deterministic widget testing
const _samplePngDataUrl =
    'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=';

void main() {
  late InMemoryTokenStorage tokenStorage;

  setUp(() {
    tokenStorage = InMemoryTokenStorage();
    ImagePickerHelper.debugPickOverride = null;
  });

  tearDown(() {
    ImagePickerHelper.debugPickOverride = null;
  });

  testWidgets('renders merchant grouping, KYC fields, photo upload, and UU PDP consent', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1280, 2400);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(() {
      tester.view.resetPhysicalSize();
      tester.view.resetDevicePixelRatio();
    });

    final apiClient = ApiClient(baseUrl: 'http://localhost:8000');
    final tenantService = TenantService(
      apiClient: apiClient,
      tokenStorage: tokenStorage,
    );

    await tester.pumpWidget(
      MaterialApp(home: OnboardingScreen(tenantService: tenantService)),
    );

    expect(find.text('Buat Bisnis Baru'), findsOneWidget);
    expect(find.byKey(const Key('business_type_toko_bangunan')), findsOneWidget);
    expect(find.byKey(const Key('business_type_minimarket')), findsOneWidget);
    expect(find.byKey(const Key('business_type_distributor')), findsOneWidget);
    expect(find.byKey(const Key('onboarding_owner_name_input')), findsOneWidget);
    expect(find.byKey(const Key('onboarding_nik_input')), findsOneWidget);
    expect(find.byKey(const Key('onboarding_nib_input')), findsOneWidget);
    expect(find.byKey(const Key('onboarding_business_name_input')), findsOneWidget);
    expect(find.byKey(const Key('onboarding_full_address_input')), findsOneWidget);
    expect(find.byKey(const Key('onboarding_description_input')), findsOneWidget);
    expect(find.byKey(const Key('onboarding_pick_location_photo_button')), findsOneWidget);
    expect(find.byKey(const Key('onboarding_pdp_consent_checkbox')), findsOneWidget);
    expect(find.byKey(const Key('onboarding_submit_button')), findsOneWidget);
  });

  testWidgets('validates required KYC fields, location photos, and UU PDP consent', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1280, 2400);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(() {
      tester.view.resetPhysicalSize();
      tester.view.resetDevicePixelRatio();
    });

    final apiClient = ApiClient(baseUrl: 'http://localhost:8000');
    final tenantService = TenantService(
      apiClient: apiClient,
      tokenStorage: tokenStorage,
    );

    await tester.pumpWidget(
      MaterialApp(home: OnboardingScreen(tenantService: tenantService)),
    );

    await tester.enterText(
      find.byKey(const Key('onboarding_outlet_code_input')),
      '',
    );
    await tester.ensureVisible(
      find.byKey(const Key('onboarding_submit_button')),
    );
    await tester.tap(find.byKey(const Key('onboarding_submit_button')));
    await tester.pump();

    expect(
      find.text('Nama lengkap pemilik wajib diisi minimal 3 karakter.'),
      findsOneWidget,
    );
    expect(find.text('NIK wajib berupa tepat 16 digit angka.'), findsOneWidget);
    expect(find.text('Nama bisnis wajib diisi.'), findsOneWidget);
    expect(find.text('Kode outlet wajib diisi.'), findsOneWidget);
  });

  testWidgets('blocks submission without UU PDP consent even when photos are uploaded', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1280, 2400);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(() {
      tester.view.resetPhysicalSize();
      tester.view.resetDevicePixelRatio();
    });

    ImagePickerHelper.debugPickOverride = () async => const PickedImageData(
          filename: 'toko.png',
          dataUrl: _samplePngDataUrl,
          sizeBytes: 120,
        );

    final apiClient = ApiClient(baseUrl: 'http://localhost:8000');
    final tenantService = TenantService(
      apiClient: apiClient,
      tokenStorage: tokenStorage,
    );

    await tester.pumpWidget(
      MaterialApp(home: OnboardingScreen(tenantService: tenantService)),
    );

    await tester.tap(find.byKey(const Key('business_type_toko_bangunan')));
    await tester.pump();

    await tester.enterText(
      find.byKey(const Key('onboarding_owner_name_input')),
      'Budi Santoso',
    );
    await tester.enterText(
      find.byKey(const Key('onboarding_nik_input')),
      '3201123456780001',
    );
    await tester.enterText(
      find.byKey(const Key('onboarding_business_name_input')),
      'TB Sumber Jaya',
    );
    await tester.enterText(
      find.byKey(const Key('onboarding_business_slug_input')),
      'tb-sumber-jaya',
    );
    await tester.enterText(
      find.byKey(const Key('onboarding_outlet_name_input')),
      'Gudang Pusat',
    );
    await tester.enterText(
      find.byKey(const Key('onboarding_full_address_input')),
      'Jl. Raya Industri No. 88 Kab. Bekasi',
    );
    await tester.enterText(
      find.byKey(const Key('onboarding_description_input')),
      'Toko material bangunan semen zak, besi, cat, dan eceran',
    );

    await tester.ensureVisible(
      find.byKey(const Key('onboarding_pick_location_photo_button')),
    );
    await tester.tap(
      find.byKey(const Key('onboarding_pick_location_photo_button')),
    );
    await tester.pumpAndSettle();

    await tester.ensureVisible(
      find.byKey(const Key('onboarding_submit_button')),
    );
    await tester.tap(find.byKey(const Key('onboarding_submit_button')));
    await tester.pump();

    expect(find.byKey(const Key('onboarding_error_banner')), findsOneWidget);
    expect(
      find.textContaining('UU PDP No. 27 Tahun 2022'),
      findsWidgets,
    );
  });

  testWidgets('submits full merchant KYC with UU PDP consent into pending verification', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1280, 2400);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(() {
      tester.view.resetPhysicalSize();
      tester.view.resetDevicePixelRatio();
    });

    ImagePickerHelper.debugPickOverride = () async => const PickedImageData(
          filename: 'lokasi-toko.png',
          dataUrl: _samplePngDataUrl,
          sizeBytes: 120,
        );

    bool successCalled = false;
    Map<String, dynamic>? capturedBody;

    final mockClient = MockClient((request) async {
      capturedBody = jsonDecode(request.body) as Map<String, dynamic>;
      return http.Response(
        jsonEncode({
          'data': {
            'tenant': {
              'id': '0192a543-0000-7000-8000-000000000001',
              'name': 'TB Sumber Jaya',
              'slug': 'tb-sumber-jaya',
              'business_type': 'toko_bangunan',
              'status': 'pending_verification',
              'verification': {
                'status': 'pending_verification',
                'nik_masked': '3201********0001',
              },
            },
            'outlet': {
              'id': '0192a543-0000-7000-8000-000000000002',
              'tenant_id': '0192a543-0000-7000-8000-000000000001',
              'name': 'Pusat',
              'code': 'PUSAT',
              'status': 'active',
            },
            'membership': {
              'id': '0192a543-0000-7000-8000-000000000003',
              'role': 'owner',
              'status': 'active',
            },
          },
          'message': 'Pendaftaran merchant dikirim. Menunggu verifikasi Admin.',
        }),
        201,
      );
    });

    final apiClient = ApiClient(
      baseUrl: 'http://localhost:8000',
      httpClient: mockClient,
    );
    final tenantService = TenantService(
      apiClient: apiClient,
      tokenStorage: tokenStorage,
    );

    await tester.pumpWidget(
      MaterialApp(
        home: OnboardingScreen(
          tenantService: tenantService,
          onSuccess: () => successCalled = true,
        ),
      ),
    );

    await tester.tap(find.byKey(const Key('business_type_toko_bangunan')));
    await tester.pump();

    await tester.enterText(
      find.byKey(const Key('onboarding_owner_name_input')),
      'Budi Santoso',
    );
    await tester.enterText(
      find.byKey(const Key('onboarding_nik_input')),
      '3201123456780001',
    );
    await tester.enterText(
      find.byKey(const Key('onboarding_business_name_input')),
      'TB Sumber Jaya',
    );
    await tester.enterText(
      find.byKey(const Key('onboarding_business_slug_input')),
      'tb-sumber-jaya',
    );
    await tester.enterText(
      find.byKey(const Key('onboarding_outlet_name_input')),
      'Pusat',
    );
    await tester.enterText(
      find.byKey(const Key('onboarding_full_address_input')),
      'Jl. Raya Industri No. 88 Kab. Bekasi',
    );
    await tester.enterText(
      find.byKey(const Key('onboarding_description_input')),
      'Toko material bangunan semen zak, besi, cat, dan eceran',
    );

    await tester.ensureVisible(
      find.byKey(const Key('onboarding_pick_location_photo_button')),
    );
    await tester.tap(
      find.byKey(const Key('onboarding_pick_location_photo_button')),
    );
    await tester.pumpAndSettle();

    await tester.ensureVisible(
      find.byKey(const Key('onboarding_pdp_consent_checkbox')),
    );
    await tester.tap(find.byKey(const Key('onboarding_pdp_consent_checkbox')));
    await tester.pump();

    await tester.ensureVisible(
      find.byKey(const Key('onboarding_submit_button')),
    );
    await tester.tap(find.byKey(const Key('onboarding_submit_button')));
    await tester.pump();
    await tester.pump();

    expect(successCalled, isTrue);
    expect(capturedBody?['business_type'], equals('toko_bangunan'));
    expect(capturedBody?['pdp_consent_accepted'], isTrue);
    expect(capturedBody?['submit_for_verification'], isTrue);
    expect(tenantService.businesses.last.isPendingVerification, isTrue);
    // Pending merchant must NOT enter active operational context yet
    expect(tenantService.activeTenant, isNull);
  });
}

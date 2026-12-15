import 'package:flutter_web_plugins/url_strategy.dart';

/// Switches Flutter Web from hash URLs (`/#/login`) to clean path URLs (`/login`).
void configureAppUrlStrategy() {
  usePathUrlStrategy();
}

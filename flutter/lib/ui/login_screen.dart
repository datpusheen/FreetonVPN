import 'package:flutter/material.dart';
import 'package:freeton_flutter/ui/motion.dart';
import 'package:freeton_flutter/state/app_controller.dart';
import 'package:freeton_flutter/theme/freeton_theme.dart';

class LoginScreen extends StatefulWidget {
  const LoginScreen({super.key, required this.controller});

  final AppController controller;

  @override
  State<LoginScreen> createState() => _LoginScreenState();
}

class _LoginScreenState extends State<LoginScreen> {
  final _userCtrl = TextEditingController();
  final _passCtrl = TextEditingController();
  final _twoFaCtrl = TextEditingController();
  late final SmoothScrollController _scrollCtrl;
  bool _obscurePass = true;

  @override
  void initState() {
    super.initState();
    _scrollCtrl = SmoothScrollController(
      smoothEnabled: () => widget.controller.animationsEnabled,
    );
  }

  @override
  void dispose() {
    _userCtrl.dispose();
    _passCtrl.dispose();
    _twoFaCtrl.dispose();
    _scrollCtrl.dispose();
    super.dispose();
  }

  void _submit() {
    if (widget.controller.isLoggingIn) return;
    widget.controller.login(_userCtrl.text, _passCtrl.text, _twoFaCtrl.text);
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final extra = Theme.of(context).extension<FreetonExtraColors>()!;

    return ListenableBuilder(
      listenable: widget.controller,
      builder: (context, _) {
        final ctrl = widget.controller;
        return SingleChildScrollView(
          controller: _scrollCtrl,
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Card(
                color: scheme.surfaceContainer,
                shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(24)),
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Column(
                    children: [
                      Image.asset(
                        'assets/logo.png',
                        width: 44,
                        height: 44,
                        errorBuilder: (_, _, _) => Icon(
                          Icons.shield_rounded,
                          size: 40,
                          color: scheme.primary,
                        ),
                      ),
                      const SizedBox(height: 8),
                      Text(
                        'Freeton VPN',
                        style: Theme.of(context).textTheme.titleLarge?.copyWith(
                              fontWeight: FontWeight.w700,
                            ),
                      ),
                      Text(
                        'by pishun • WireGuard Client',
                        style: Theme.of(context).textTheme.labelMedium?.copyWith(
                              color: scheme.primary,
                            ),
                      ),
                      const SizedBox(height: 10),
                      Container(
                        width: double.infinity,
                        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                        decoration: BoxDecoration(
                          color: scheme.primaryContainer,
                          borderRadius: BorderRadius.circular(12),
                        ),
                        child: Text(
                          'Phiên đăng nhập được mã hóa & lưu trong Windows Credential Manager.',
                          textAlign: TextAlign.center,
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: scheme.onPrimaryContainer,
                              ),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: 14),
              TextField(
                key: const Key('login_email_field'),
                controller: _userCtrl,
                enabled: !ctrl.isLoggingIn && !ctrl.needsTwoFactor,
                decoration: const InputDecoration(
                  labelText: 'Email / Tên đăng nhập Proton',
                  hintText: 'name@proton.me',
                  prefixIcon: Icon(Icons.mail_outline_rounded),
                ),
                onSubmitted: (_) => _submit(),
              ),
              const SizedBox(height: 10),
              TextField(
                key: const Key('login_password_field'),
                controller: _passCtrl,
                obscureText: _obscurePass,
                enabled: !ctrl.isLoggingIn && !ctrl.needsTwoFactor,
                decoration: InputDecoration(
                  labelText: 'Mật khẩu Proton',
                  prefixIcon: const Icon(Icons.lock_outline_rounded),
                  suffixIcon: IconButton(
                    icon: Icon(_obscurePass ? Icons.visibility_outlined : Icons.visibility_off_outlined),
                    onPressed: () => setState(() => _obscurePass = !_obscurePass),
                  ),
                ),
                onSubmitted: (_) => _submit(),
              ),
              MotionReveal(
                enabled: ctrl.animationsEnabled,
                visible: ctrl.needsTwoFactor,
                child: Padding(
                  padding: const EdgeInsets.only(top: 10),
                  child: TextField(
                    key: const Key('login_2fa_field'),
                    controller: _twoFaCtrl,
                    enabled: !ctrl.isLoggingIn,
                    decoration: const InputDecoration(
                      labelText: 'Mã xác thực 2FA / Recovery Code',
                      hintText: '6 chữ số',
                      prefixIcon: Icon(Icons.shield_outlined),
                    ),
                    onSubmitted: (_) => _submit(),
                  ),
                ),
              ),
              Builder(
                builder: (context) {
                  final String? messageKind;
                  final Widget? banner;
                  if (ctrl.loginCaptchaMessage != null) {
                    messageKind = 'captcha';
                    banner = Container(
                      key: const ValueKey('captcha'),
                      padding: const EdgeInsets.all(12),
                      decoration: BoxDecoration(
                        color: extra.warningContainer,
                        borderRadius: BorderRadius.circular(14),
                      ),
                      child: Text(
                        ctrl.loginCaptchaMessage!,
                        style: Theme.of(context).textTheme.bodySmall?.copyWith(
                              color: extra.onWarningContainer,
                            ),
                      ),
                    );
                  } else if (ctrl.loginErrorMessage != null) {
                    messageKind = 'error';
                    banner = Container(
                      key: const ValueKey('error'),
                      padding: const EdgeInsets.all(12),
                      decoration: BoxDecoration(
                        color: scheme.errorContainer,
                        borderRadius: BorderRadius.circular(14),
                      ),
                      child: Text(
                        ctrl.loginErrorMessage!,
                        style: Theme.of(context).textTheme.bodySmall?.copyWith(
                              color: scheme.onErrorContainer,
                            ),
                      ),
                    );
                  } else if (ctrl.loginStatusText != null) {
                    messageKind = 'status';
                    banner = Container(
                      key: const ValueKey('status'),
                      padding: const EdgeInsets.all(10),
                      decoration: BoxDecoration(
                        color: scheme.surfaceContainerHigh,
                        borderRadius: BorderRadius.circular(12),
                      ),
                      child: Text(
                        ctrl.loginStatusText!,
                        style: Theme.of(context).textTheme.bodySmall,
                      ),
                    );
                  } else {
                    messageKind = null;
                    banner = null;
                  }
                  return MotionReveal(
                    enabled: ctrl.animationsEnabled,
                    visible: messageKind != null,
                    child: banner == null
                        ? const SizedBox.shrink()
                        : Padding(
                            padding: const EdgeInsets.only(top: 10),
                            child: MotionSwitcher(
                              enabled: ctrl.animationsEnabled,
                              alignment: Alignment.centerLeft,
                              child: banner,
                            ),
                          ),
                  );
                },
              ),
              const SizedBox(height: 14),
              FilledButton.icon(
                onPressed: ctrl.isLoggingIn ? null : _submit,
                icon: ctrl.isLoggingIn
                    ? const SizedBox(
                        width: 16,
                        height: 16,
                        child: CircularProgressIndicator(strokeWidth: 2),
                      )
                    : const Icon(Icons.login_rounded),
                label: Text(ctrl.isLoggingIn ? 'Đang xử lý...' : 'Đăng nhập'),
                style: FilledButton.styleFrom(
                  minimumSize: const Size.fromHeight(44),
                ),
              ),
              MotionReveal(
                enabled: ctrl.animationsEnabled,
                visible: ctrl.needsTwoFactor,
                child: Padding(
                  padding: const EdgeInsets.only(top: 6),
                  child: TextButton(
                    onPressed: ctrl.isLoggingIn ? null : ctrl.resetTwoFactor,
                    child: const Text('Đổi tài khoản / Nhập lại'),
                  ),
                ),
              ),
              if (ctrl.showBackOnLogin) ...[
                const SizedBox(height: 8),
                TextButton(
                  onPressed: ctrl.closeLoginOverride,
                  child: const Text('Quay lại'),
                ),
              ],
            ],
          ),
        );
      },
    );
  }
}

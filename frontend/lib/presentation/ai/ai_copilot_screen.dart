import 'package:flutter/material.dart';
import '../../core/ai/ai_copilot_models.dart';
import '../../core/ai/ai_copilot_service.dart';
import '../../core/theme/app_theme.dart';

class AiCopilotScreen extends StatefulWidget {
  final AiCopilotService copilotService;

  const AiCopilotScreen({super.key, required this.copilotService});

  @override
  State<AiCopilotScreen> createState() => _AiCopilotScreenState();
}

class _AiCopilotScreenState extends State<AiCopilotScreen> {
  final _inputController = TextEditingController();
  final _scrollController = ScrollController();

  final List<String> _quickSuggestions = [
    'Omzet hari ini?',
    'Produk paling laku minggu ini?',
    'Cek stok kopi?',
    'Prediksi penjualan minggu depan?',
    'Cek anomali hari ini?',
  ];

  @override
  void initState() {
    super.initState();
    widget.copilotService.addListener(_onServiceChanged);
  }

  @override
  void dispose() {
    widget.copilotService.removeListener(_onServiceChanged);
    _inputController.dispose();
    _scrollController.dispose();
    super.dispose();
  }

  void _onServiceChanged() {
    if (mounted) {
      setState(() {});
      _scrollToBottom();
    }
  }

  void _scrollToBottom() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (_scrollController.hasClients) {
        _scrollController.animateTo(
          _scrollController.position.maxScrollExtent,
          duration: const Duration(milliseconds: 300),
          curve: Curves.easeOut,
        );
      }
    });
  }

  void _sendMessage([String? presetText]) {
    final text = presetText ?? _inputController.text;
    if (text.trim().isEmpty) return;
    _inputController.clear();
    widget.copilotService.askQuestion(text);
  }

  @override
  Widget build(BuildContext context) {
    final service = widget.copilotService;
    final messages = service.messages;

    return Scaffold(
      backgroundColor: AppColors.canvas,
      appBar: AppBar(
        title: Row(
          children: [
            Container(
              width: 34,
              height: 34,
              decoration: BoxDecoration(
                color: AppColors.pastelLavender,
                borderRadius: BorderRadius.circular(10),
              ),
              child: const Icon(
                Icons.auto_awesome_rounded,
                color: AppColors.violet,
                size: 18,
              ),
            ),
            const SizedBox(width: 10),
            const Text('AI Business Copilot'),
          ],
        ),
        actions: [
          IconButton(
            icon: const Icon(Icons.delete_sweep_outlined),
            onPressed: () => service.clearHistory(),
            tooltip: 'Bersihkan Percakapan',
          ),
        ],
      ),
      body: Column(
        children: [
          Container(
            height: 54,
            color: AppColors.surface,
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
            child: ListView.separated(
              scrollDirection: Axis.horizontal,
              itemCount: _quickSuggestions.length,
              separatorBuilder: (_, _) => const SizedBox(width: 8),
              itemBuilder: (context, index) {
                final suggestion = _quickSuggestions[index];
                return ActionChip(
                  backgroundColor: AppColors.pastelSky,
                  side: const BorderSide(color: AppColors.pastelSkyBorder),
                  label: Text(
                    suggestion,
                    style: const TextStyle(
                      fontSize: 12.2,
                      color: AppColors.primaryDark,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                  avatar: const Icon(
                    Icons.lightbulb_outline_rounded,
                    size: 14,
                    color: AppColors.primary,
                  ),
                  onPressed:
                      service.isLoading ? null : () => _sendMessage(suggestion),
                );
              },
            ),
          ),
          const Divider(height: 1),
          Expanded(
            child: ListView.builder(
              controller: _scrollController,
              padding: const EdgeInsets.all(18),
              itemCount: messages.length,
              itemBuilder: (context, index) {
                final msg = messages[index];
                return _buildMessageBubble(msg);
              },
            ),
          ),
          if (service.isLoading)
            Container(
              padding: const EdgeInsets.symmetric(vertical: 8, horizontal: 18),
              child: const Row(
                children: [
                  SizedBox(
                    width: 16,
                    height: 16,
                    child: CircularProgressIndicator(
                      strokeWidth: 2,
                      color: AppColors.primary,
                    ),
                  ),
                  SizedBox(width: 10),
                  Text(
                    'Asisten sedang menyiapkan jawaban...',
                    style: TextStyle(
                      fontSize: 12.5,
                      color: AppColors.textMuted,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ],
              ),
            ),
          Container(
            padding: const EdgeInsets.all(14),
            decoration: const BoxDecoration(
              color: AppColors.surface,
              border: Border(top: BorderSide(color: AppColors.border)),
            ),
            child: SafeArea(
              child: Row(
                children: [
                  Expanded(
                    child: TextField(
                      controller: _inputController,
                      decoration: InputDecoration(
                        hintText:
                            'Tanyakan sesuatu (omzet, stok, menu terlaris)...',
                        filled: true,
                        fillColor: AppColors.surfaceInput,
                        border: OutlineInputBorder(
                          borderRadius: BorderRadius.circular(999),
                          borderSide: const BorderSide(color: AppColors.border),
                        ),
                        enabledBorder: OutlineInputBorder(
                          borderRadius: BorderRadius.circular(999),
                          borderSide: const BorderSide(color: AppColors.border),
                        ),
                        contentPadding: const EdgeInsets.symmetric(
                          horizontal: 18,
                          vertical: 11,
                        ),
                        isDense: true,
                      ),
                      onSubmitted: (_) => _sendMessage(),
                    ),
                  ),
                  const SizedBox(width: 10),
                  IconButton.filled(
                    style: IconButton.styleFrom(
                      backgroundColor: AppColors.primary,
                      foregroundColor: Colors.white,
                    ),
                    onPressed: service.isLoading ? null : () => _sendMessage(),
                    icon: const Icon(Icons.send_rounded, size: 19),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildMessageBubble(CopilotChatMessage msg) {
    if (msg.isUser) {
      return Align(
        alignment: Alignment.centerRight,
        child: Container(
          margin: const EdgeInsets.only(bottom: 12, left: 48),
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
          decoration: const BoxDecoration(
            gradient: LinearGradient(
              colors: [AppColors.skyBright, AppColors.primary],
            ),
            borderRadius: BorderRadius.only(
              topLeft: Radius.circular(18),
              topRight: Radius.circular(18),
              bottomLeft: Radius.circular(18),
            ),
          ),
          child: Text(
            msg.text,
            style: const TextStyle(
              color: Colors.white,
              fontSize: 14.5,
              fontWeight: FontWeight.w500,
            ),
          ),
        ),
      );
    }

    return Align(
      alignment: Alignment.centerLeft,
      child: Container(
        margin: const EdgeInsets.only(bottom: 16, right: 32),
        padding: const EdgeInsets.all(16),
        decoration: BoxDecoration(
          color: AppColors.surface,
          borderRadius: const BorderRadius.only(
            topLeft: Radius.circular(18),
            topRight: Radius.circular(18),
            bottomRight: Radius.circular(18),
          ),
          border: Border.all(color: AppColors.border),
          boxShadow: AppCardShadows.soft,
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Row(
              children: [
                CircleAvatar(
                  radius: 13,
                  backgroundColor: AppColors.pastelLavender,
                  child: Icon(
                    Icons.auto_awesome_rounded,
                    size: 14,
                    color: AppColors.violet,
                  ),
                ),
                SizedBox(width: 8),
                Text(
                  'Asisten Usaha Pintar',
                  style: TextStyle(
                    fontWeight: FontWeight.w800,
                    fontSize: 13,
                    color: AppColors.textPrimary,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 8),
            SelectableText(
              msg.text,
              style: const TextStyle(
                fontSize: 14.5,
                height: 1.5,
                color: AppColors.textPrimary,
              ),
            ),
            if (msg.responseData != null) ...[
              const Divider(height: 16),
              Row(
                children: [
                  const Icon(
                    Icons.verified_outlined,
                    size: 13,
                    color: AppColors.textMuted,
                  ),
                  const SizedBox(width: 5),
                  Text(
                    'Sumber: ${msg.responseData!.source} • Periode: ${msg.responseData!.period}',
                    style: const TextStyle(
                      fontSize: 11.5,
                      color: AppColors.textMuted,
                    ),
                  ),
                ],
              ),
            ],
          ],
        ),
      ),
    );
  }
}

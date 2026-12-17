import 'package:material_ui/material_ui.dart';

import '../../core/app_strings.dart';
import '../../core/viber_models.dart';

Future<(String question, List<String> options)?> showCreatePollDialog(
  BuildContext context,
) async {
  final tr = AppStrings.of(context);
  final qCtrl = TextEditingController();
  final optCtrls = [TextEditingController(), TextEditingController()];

  final res = await showDialog<(String, List<String>)>(
    context: context,
    builder: (ctx) => StatefulBuilder(
      builder: (ctx, setState) => AlertDialog(
        title: Text(tr.createPollTitle),
        content: SizedBox(
          width: 400,
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                TextField(
                  controller: qCtrl,
                  autofocus: true,
                  decoration: InputDecoration(
                    labelText: tr.pollQuestionHint,
                    border: const OutlineInputBorder(),
                  ),
                ),
                const SizedBox(height: 12),
                for (var i = 0; i < optCtrls.length; i++)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 8),
                    child: Row(
                      children: [
                        Expanded(
                          child: TextField(
                            controller: optCtrls[i],
                            decoration: InputDecoration(
                              labelText: '${tr.pollOptionHint} ${i + 1}',
                              isDense: true,
                              border: const OutlineInputBorder(),
                            ),
                          ),
                        ),
                        if (optCtrls.length > 2)
                          IconButton(
                            onPressed: () => setState(() {
                              final c = optCtrls.removeAt(i);
                              c.dispose();
                            }),
                            icon: const Icon(Icons.close_rounded, size: 18),
                          ),
                      ],
                    ),
                  ),
                if (optCtrls.length < 6)
                  Align(
                    alignment: Alignment.centerLeft,
                    child: TextButton.icon(
                      onPressed: () =>
                          setState(() => optCtrls.add(TextEditingController())),
                      icon: const Icon(Icons.add_rounded, size: 18),
                      label: Text(tr.addOptionLabel),
                    ),
                  ),
              ],
            ),
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: Text(tr.cancelLabel),
          ),
          FilledButton(
            onPressed: () {
              final q = qCtrl.text.trim();
              final opts = optCtrls
                  .map((c) => c.text.trim())
                  .where((s) => s.isNotEmpty)
                  .toList();
              if (q.isEmpty || opts.length < 2) return;
              Navigator.of(ctx).pop((q, opts));
            },
            child: Text(tr.sendLabel),
          ),
        ],
      ),
    ),
  );

  qCtrl.dispose();
  for (final c in optCtrls) {
    c.dispose();
  }
  return res;
}

Future<(double lat, double lon, String address)?> showSendLocationDialog(
  BuildContext context,
) async {
  final tr = AppStrings.of(context);
  final latCtrl = TextEditingController(text: '53.9006');
  final lonCtrl = TextEditingController(text: '27.5590');
  final addrCtrl = TextEditingController();

  final res = await showDialog<(double, double, String)>(
    context: context,
    builder: (ctx) => AlertDialog(
      title: Text(tr.sendLocationTitle),
      content: SizedBox(
        width: 360,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Row(
              children: [
                Expanded(
                  child: TextField(
                    controller: latCtrl,
                    keyboardType:
                        const TextInputType.numberWithOptions(decimal: true, signed: true),
                    decoration: InputDecoration(
                      labelText: tr.latitudeLabel,
                      isDense: true,
                      border: const OutlineInputBorder(),
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: TextField(
                    controller: lonCtrl,
                    keyboardType:
                        const TextInputType.numberWithOptions(decimal: true, signed: true),
                    decoration: InputDecoration(
                      labelText: tr.longitudeLabel,
                      isDense: true,
                      border: const OutlineInputBorder(),
                    ),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 12),
            TextField(
              controller: addrCtrl,
              decoration: InputDecoration(
                labelText: tr.addressOptionalLabel,
                isDense: true,
                border: const OutlineInputBorder(),
              ),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(ctx).pop(),
          child: Text(tr.cancelLabel),
        ),
        FilledButton(
          onPressed: () {
            final lat = double.tryParse(latCtrl.text.trim().replaceAll(',', '.'));
            final lon = double.tryParse(lonCtrl.text.trim().replaceAll(',', '.'));
            if (lat == null || lon == null) return;
            if (lat.abs() > 90 || lon.abs() > 180) return;
            Navigator.of(ctx).pop((lat, lon, addrCtrl.text.trim()));
          },
          child: Text(tr.sendLabel),
        ),
      ],
    ),
  );

  latCtrl.dispose();
  lonCtrl.dispose();
  addrCtrl.dispose();
  return res;
}

Future<(String name, String phone)?> showSendContactDialog(
  BuildContext context,
  List<ViberContact> contacts,
) async {
  final tr = AppStrings.of(context);
  final filterCtrl = TextEditingController();
  final res = await showDialog<(String, String)>(
    context: context,
    builder: (ctx) => StatefulBuilder(
      builder: (ctx, setState) {
        final q = filterCtrl.text.trim().toLowerCase();
        final filtered = contacts.where((c) {
          if (q.isEmpty) return true;
          return c.name.toLowerCase().contains(q) ||
              c.phoneNumber.toLowerCase().contains(q);
        }).toList();
        return AlertDialog(
          title: Text(tr.sendContactTitle),
          content: SizedBox(
            width: 380,
            height: 360,
            child: Column(
              children: [
                TextField(
                  controller: filterCtrl,
                  onChanged: (_) => setState(() {}),
                  decoration: InputDecoration(
                    hintText: tr.searchChats,
                    prefixIcon: const Icon(Icons.search_rounded, size: 18),
                    isDense: true,
                    border: const OutlineInputBorder(),
                  ),
                ),
                const SizedBox(height: 8),
                Expanded(
                  child: ListView.builder(
                    itemCount: filtered.length,
                    itemBuilder: (_, idx) {
                      final c = filtered[idx];
                      final name = c.name.isNotEmpty ? c.name : c.phoneNumber;
                      return ListTile(
                        dense: true,
                        leading: CircleAvatar(
                          radius: 16,
                          child: Text(
                            name.isNotEmpty ? name[0].toUpperCase() : '?',
                          ),
                        ),
                        title: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis),
                        subtitle: c.phoneNumber.isNotEmpty ? Text(c.phoneNumber) : null,
                        onTap: () => Navigator.of(ctx).pop((name, c.phoneNumber)),
                      );
                    },
                  ),
                ),
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(),
              child: Text(tr.cancelLabel),
            ),
          ],
        );
      },
    ),
  );
  filterCtrl.dispose();
  return res;
}

Future<String?> showForwardMessageDialog(
  BuildContext context,
  List<ViberChat> chats,
) async {
  final tr = AppStrings.of(context);
  final filterCtrl = TextEditingController();
  final res = await showDialog<String>(
    context: context,
    builder: (ctx) => StatefulBuilder(
      builder: (ctx, setState) {
        final q = filterCtrl.text.trim().toLowerCase();
        final filtered = chats.where((c) {
          if (q.isEmpty) return true;
          return c.name.toLowerCase().contains(q) ||
              c.peerNumber.toLowerCase().contains(q);
        }).toList();
        return AlertDialog(
          title: Text(tr.forwardToTitle),
          content: SizedBox(
            width: 380,
            height: 360,
            child: Column(
              children: [
                TextField(
                  controller: filterCtrl,
                  onChanged: (_) => setState(() {}),
                  decoration: InputDecoration(
                    hintText: tr.searchChats,
                    prefixIcon: const Icon(Icons.search_rounded, size: 18),
                    isDense: true,
                    border: const OutlineInputBorder(),
                  ),
                ),
                const SizedBox(height: 8),
                Expanded(
                  child: ListView.builder(
                    itemCount: filtered.length,
                    itemBuilder: (_, idx) {
                      final c = filtered[idx];
                      final title = c.isMyNotes ? tr.myNotesTitle : c.name;
                      return ListTile(
                        dense: true,
                        leading: CircleAvatar(
                          radius: 16,
                          child: Icon(
                            c.isMyNotes
                                ? Icons.bookmark_rounded
                                : (c.isGroup
                                    ? Icons.group_rounded
                                    : Icons.person_rounded),
                            size: 16,
                          ),
                        ),
                        title: Text(title, maxLines: 1, overflow: TextOverflow.ellipsis),
                        onTap: () => Navigator.of(ctx).pop(c.id),
                      );
                    },
                  ),
                ),
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(),
              child: Text(tr.cancelLabel),
            ),
          ],
        );
      },
    ),
  );
  filterCtrl.dispose();
  return res;
}

Future<(String name, List<String> members)?> showCreateGroupDialog(
  BuildContext context,
  List<ViberContact> contacts,
) async {
  final tr = AppStrings.of(context);
  final nameCtrl = TextEditingController();
  final filterCtrl = TextEditingController();
  final selected = <String>{};

  final res = await showDialog<(String, List<String>)>(
    context: context,
    builder: (ctx) => StatefulBuilder(
      builder: (ctx, setState) {
        final q = filterCtrl.text.trim().toLowerCase();
        final filtered = contacts.where((c) {
          if (c.phoneNumber.isEmpty) return false;
          if (q.isEmpty) return true;
          return c.name.toLowerCase().contains(q) ||
              c.phoneNumber.toLowerCase().contains(q);
        }).toList();
        return AlertDialog(
          title: Text(tr.newGroupTitle),
          content: SizedBox(
            width: 400,
            height: 400,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                TextField(
                  controller: nameCtrl,
                  autofocus: true,
                  decoration: InputDecoration(
                    labelText: tr.groupNameHint,
                    isDense: true,
                    border: const OutlineInputBorder(),
                  ),
                ),
                const SizedBox(height: 10),
                TextField(
                  controller: filterCtrl,
                  onChanged: (_) => setState(() {}),
                  decoration: InputDecoration(
                    hintText: tr.selectMembersLabel,
                    prefixIcon: const Icon(Icons.search_rounded, size: 18),
                    isDense: true,
                    border: const OutlineInputBorder(),
                  ),
                ),
                const SizedBox(height: 6),
                Expanded(
                  child: ListView.builder(
                    itemCount: filtered.length,
                    itemBuilder: (_, idx) {
                      final c = filtered[idx];
                      final key = c.phoneNumber;
                      final checked = selected.contains(key);
                      return CheckboxListTile(
                        dense: true,
                        value: checked,
                        title: Text(
                          c.name.isNotEmpty ? c.name : c.phoneNumber,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                        subtitle: Text(c.phoneNumber),
                        onChanged: (v) => setState(() {
                          if (v == true) {
                            selected.add(key);
                          } else {
                            selected.remove(key);
                          }
                        }),
                      );
                    },
                  ),
                ),
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(),
              child: Text(tr.cancelLabel),
            ),
            FilledButton(
              onPressed: () {
                final name = nameCtrl.text.trim();
                if (name.isEmpty) return;
                Navigator.of(ctx).pop((name, selected.toList()));
              },
              child: Text(tr.createLabel),
            ),
          ],
        );
      },
    ),
  );
  nameCtrl.dispose();
  filterCtrl.dispose();
  return res;
}

Future<(String phone, String name)?> showAddContactDialog(
  BuildContext context,
) async {
  final tr = AppStrings.of(context);
  final phoneCtrl = TextEditingController();
  final nameCtrl = TextEditingController();

  final res = await showDialog<(String, String)>(
    context: context,
    builder: (ctx) => AlertDialog(
      title: Text(tr.addContactTitle),
      content: SizedBox(
        width: 340,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            TextField(
              controller: phoneCtrl,
              autofocus: true,
              decoration: InputDecoration(
                labelText: tr.phoneNumberHint,
                isDense: true,
                border: const OutlineInputBorder(),
              ),
            ),
            const SizedBox(height: 12),
            TextField(
              controller: nameCtrl,
              decoration: InputDecoration(
                labelText: tr.contactNameHint,
                isDense: true,
                border: const OutlineInputBorder(),
              ),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(ctx).pop(),
          child: Text(tr.cancelLabel),
        ),
        FilledButton(
          onPressed: () {
            final phone = phoneCtrl.text.trim();
            if (phone.isEmpty) return;
            Navigator.of(ctx).pop((phone, nameCtrl.text.trim()));
          },
          child: Text(tr.saveLabel),
        ),
      ],
    ),
  );
  phoneCtrl.dispose();
  nameCtrl.dispose();
  return res;
}

Future<String?> showTextInputDialog(
  BuildContext context, {
  required String title,
  required String hint,
  String initialValue = '',
  String? confirmLabel,
}) async {
  final tr = AppStrings.of(context);
  final ctrl = TextEditingController(text: initialValue);
  final res = await showDialog<String>(
    context: context,
    builder: (ctx) => AlertDialog(
      title: Text(title),
      content: SizedBox(
        width: 360,
        child: TextField(
          controller: ctrl,
          autofocus: true,
          onSubmitted: (v) {
            if (v.trim().isNotEmpty) Navigator.of(ctx).pop(v.trim());
          },
          decoration: InputDecoration(
            hintText: hint,
            isDense: true,
            border: const OutlineInputBorder(),
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(ctx).pop(),
          child: Text(tr.cancelLabel),
        ),
        FilledButton(
          onPressed: () {
            final t = ctrl.text.trim();
            if (t.isEmpty) return;
            Navigator.of(ctx).pop(t);
          },
          child: Text(confirmLabel ?? tr.saveLabel),
        ),
      ],
    ),
  );
  ctrl.dispose();
  return res;
}

#ifndef RUNNER_FLUTTER_WINDOW_H_
#define RUNNER_FLUTTER_WINDOW_H_

#include <flutter/dart_project.h>
#include <flutter/flutter_view_controller.h>
#include <flutter/method_channel.h>
#include <flutter/standard_method_codec.h>

#include <shellapi.h>

#include <memory>

#include "win32_window.h"

// A window that does nothing but host a Flutter view.
class FlutterWindow : public Win32Window {
 public:
  // Creates a new FlutterWindow hosting a Flutter view running |project|.
  explicit FlutterWindow(const flutter::DartProject& project);
  virtual ~FlutterWindow();

 protected:
  // Win32Window:
  bool OnCreate() override;
  void OnDestroy() override;
  LRESULT MessageHandler(HWND window, UINT const message, WPARAM const wparam,
                         LPARAM const lparam) noexcept override;

 private:
  void SetupDesktopShell();
  void RemoveTrayIcon();
  void ShowTrayContextMenu(HWND hwnd);
  void ShowTrayNotification(const std::wstring& title,
                            const std::wstring& body,
                            const std::wstring& avatar_path,
                            bool play_sound);
  void ApplyCustomAppIcon(uint32_t bg_argb, uint32_t fg_argb);
  void DestroyCustomIcons();

  // The project to run.
  flutter::DartProject project_;

  // The Flutter instance hosted by this window.
  std::unique_ptr<flutter::FlutterViewController> flutter_controller_;
  std::unique_ptr<flutter::MethodChannel<flutter::EncodableValue>>
      desktop_channel_;

  NOTIFYICONDATAW tray_icon_{};
  bool tray_icon_added_ = false;
  bool minimize_to_tray_ = true;
  bool force_quit_ = false;
  HICON custom_icon_big_ = nullptr;
  HICON custom_icon_small_ = nullptr;
  HICON custom_balloon_icon_ = nullptr;
};

#endif  // RUNNER_FLUTTER_WINDOW_H_

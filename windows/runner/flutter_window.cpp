#include "flutter_window.h"

#include <optional>
#include <string>
#include <vector>

#include "flutter/generated_plugin_registrant.h"
#include "resource.h"

namespace {

constexpr UINT kTrayCallbackMsg = WM_APP + 101;
constexpr UINT kTrayIconId = 1;
constexpr UINT kTrayCmdOpen = 41001;
constexpr UINT kTrayCmdQuit = 41002;

std::wstring Utf8ToWide(const std::string& utf8) {
  if (utf8.empty()) return L"";
  int len = MultiByteToWideChar(CP_UTF8, 0, utf8.c_str(),
                                static_cast<int>(utf8.size()), nullptr, 0);
  if (len <= 0) return L"";
  std::wstring out(len, L'\0');
  MultiByteToWideChar(CP_UTF8, 0, utf8.c_str(), static_cast<int>(utf8.size()),
                      out.data(), len);
  return out;
}

std::string WideToUtf8(const std::wstring& wide) {
  if (wide.empty()) return "";
  int len = WideCharToMultiByte(CP_UTF8, 0, wide.c_str(),
                                static_cast<int>(wide.size()), nullptr, 0,
                                nullptr, nullptr);
  if (len <= 0) return "";
  std::string out(len, '\0');
  WideCharToMultiByte(CP_UTF8, 0, wide.c_str(), static_cast<int>(wide.size()),
                      out.data(), len, nullptr, nullptr);
  return out;
}

void CopyTruncated(wchar_t* dst, size_t dst_count, const std::wstring& src) {
  if (dst_count == 0) return;
  size_t n = src.size() < (dst_count - 1) ? src.size() : (dst_count - 1);
  if (n > 0) {
    wcsncpy_s(dst, dst_count, src.c_str(), n);
  }
  dst[n] = L'\0';
}

}  // namespace

FlutterWindow::FlutterWindow(const flutter::DartProject& project)
    : project_(project) {}

FlutterWindow::~FlutterWindow() { RemoveTrayIcon(); }

bool FlutterWindow::OnCreate() {
  if (!Win32Window::OnCreate()) {
    return false;
  }

  RECT frame = GetClientArea();

  // The size here must match the window dimensions to avoid unnecessary surface
  // creation / destruction in the startup path.
  flutter_controller_ = std::make_unique<flutter::FlutterViewController>(
      frame.right - frame.left, frame.bottom - frame.top, project_);
  // Ensure that basic setup of the controller was successful.
  if (!flutter_controller_->engine() || !flutter_controller_->view()) {
    return false;
  }
  RegisterPlugins(flutter_controller_->engine());
  SetChildContent(flutter_controller_->view()->GetNativeWindow());
  SetupDesktopShell();

  flutter_controller_->engine()->SetNextFrameCallback([&]() {
    this->Show();
  });

  // Flutter can complete the first frame before the "show window" callback is
  // registered. The following call ensures a frame is pending to ensure the
  // window is shown. It is a no-op if the first frame hasn't completed yet.
  flutter_controller_->ForceRedraw();

  return true;
}

void FlutterWindow::SetupDesktopShell() {
  HWND hwnd = GetHandle();
  if (!hwnd || !flutter_controller_) return;

  // Accept OS file drag-and-drop onto both the top-level window and child view
  DragAcceptFiles(hwnd, TRUE);
  HWND child = flutter_controller_->view()->GetNativeWindow();
  if (child) {
    DragAcceptFiles(child, TRUE);
  }

  // Register Windows system tray icon
  ZeroMemory(&tray_icon_, sizeof(tray_icon_));
  tray_icon_.cbSize = sizeof(NOTIFYICONDATAW);
  tray_icon_.hWnd = hwnd;
  tray_icon_.uID = kTrayIconId;
  tray_icon_.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
  tray_icon_.uCallbackMessage = kTrayCallbackMsg;
  tray_icon_.hIcon =
      LoadIcon(GetModuleHandle(nullptr), MAKEINTRESOURCE(IDI_APP_ICON));
  CopyTruncated(tray_icon_.szTip, _countof(tray_icon_.szTip), L"Vitter");
  if (Shell_NotifyIconW(NIM_ADD, &tray_icon_)) {
    tray_icon_added_ = true;
  }

  // Register MethodChannel("vitter/desktop")
  desktop_channel_ =
      std::make_unique<flutter::MethodChannel<flutter::EncodableValue>>(
          flutter_controller_->engine()->messenger(), "vitter/desktop",
          &flutter::StandardMethodCodec::GetInstance());

  desktop_channel_->SetMethodCallHandler(
      [this](const flutter::MethodCall<flutter::EncodableValue>& call,
             std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>>
                 result) {
        const auto& method = call.method_name();
        if (method == "setMinimizeToTray") {
          if (const auto* val = std::get_if<bool>(call.arguments())) {
            minimize_to_tray_ = *val;
          }
          result->Success();
        } else if (method == "showNotification") {
          if (const auto* map =
                  std::get_if<flutter::EncodableMap>(call.arguments())) {
            std::string title = "Vitter";
            std::string body;
            bool sound = true;
            auto it_t = map->find(flutter::EncodableValue("title"));
            if (it_t != map->end()) {
              if (const auto* s = std::get_if<std::string>(&it_t->second)) {
                title = *s;
              }
            }
            auto it_b = map->find(flutter::EncodableValue("body"));
            if (it_b != map->end()) {
              if (const auto* s = std::get_if<std::string>(&it_b->second)) {
                body = *s;
              }
            }
            auto it_s = map->find(flutter::EncodableValue("sound"));
            if (it_s != map->end()) {
              if (const auto* b = std::get_if<bool>(&it_s->second)) {
                sound = *b;
              }
            }
            ShowTrayNotification(Utf8ToWide(title), Utf8ToWide(body), sound);
          }
          result->Success();
        } else if (method == "quitApp") {
          force_quit_ = true;
          RemoveTrayIcon();
          if (HWND h = GetHandle()) {
            DestroyWindow(h);
          }
          result->Success();
        } else {
          result->NotImplemented();
        }
      });
}

void FlutterWindow::RemoveTrayIcon() {
  if (tray_icon_added_) {
    Shell_NotifyIconW(NIM_DELETE, &tray_icon_);
    tray_icon_added_ = false;
  }
}

void FlutterWindow::ShowTrayContextMenu(HWND hwnd) {
  HMENU menu = CreatePopupMenu();
  if (!menu) return;
  AppendMenuW(menu, MF_STRING, kTrayCmdOpen, L"Open Vitter");
  AppendMenuW(menu, MF_SEPARATOR, 0, nullptr);
  AppendMenuW(menu, MF_STRING, kTrayCmdQuit, L"Quit");

  POINT pt{};
  GetCursorPos(&pt);
  SetForegroundWindow(hwnd);
  UINT cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, pt.x, pt.y, 0,
                            hwnd, nullptr);
  DestroyMenu(menu);

  if (cmd == kTrayCmdOpen) {
    ShowWindow(hwnd, SW_RESTORE);
    SetForegroundWindow(hwnd);
  } else if (cmd == kTrayCmdQuit) {
    force_quit_ = true;
    RemoveTrayIcon();
    DestroyWindow(hwnd);
  }
}

void FlutterWindow::ShowTrayNotification(const std::wstring& title,
                                         const std::wstring& body,
                                         bool play_sound) {
  if (!tray_icon_added_) return;
  tray_icon_.uFlags = NIF_INFO;
  tray_icon_.dwInfoFlags = NIIF_INFO | (play_sound ? 0 : NIIF_NOSOUND);
  CopyTruncated(tray_icon_.szInfoTitle, _countof(tray_icon_.szInfoTitle),
                title.empty() ? L"Vitter" : title);
  CopyTruncated(tray_icon_.szInfo, _countof(tray_icon_.szInfo), body);
  Shell_NotifyIconW(NIM_MODIFY, &tray_icon_);
  if (play_sound) {
    MessageBeep(MB_OK);
  }
}

void FlutterWindow::OnDestroy() {
  RemoveTrayIcon();
  desktop_channel_.reset();
  if (flutter_controller_) {
    flutter_controller_ = nullptr;
  }

  Win32Window::OnDestroy();
}

LRESULT
FlutterWindow::MessageHandler(HWND hwnd, UINT const message,
                              WPARAM const wparam,
                              LPARAM const lparam) noexcept {
  // Handle Windows file drag-and-drop
  if (message == WM_DROPFILES) {
    HDROP hdrop = reinterpret_cast<HDROP>(wparam);
    UINT count = DragQueryFileW(hdrop, 0xFFFFFFFF, nullptr, 0);
    flutter::EncodableList paths;
    for (UINT i = 0; i < count; ++i) {
      UINT len = DragQueryFileW(hdrop, i, nullptr, 0);
      if (len > 0) {
        std::wstring buf(len + 1, L'\0');
        DragQueryFileW(hdrop, i, buf.data(), len + 1);
        buf.resize(len);
        paths.emplace_back(WideToUtf8(buf));
      }
    }
    DragFinish(hdrop);
    if (!paths.empty() && desktop_channel_) {
      desktop_channel_->InvokeMethod(
          "filesDropped",
          std::make_unique<flutter::EncodableValue>(std::move(paths)));
    }
    return 0;
  }

  // Tray icon interactions
  if (message == kTrayCallbackMsg) {
    if (lparam == WM_LBUTTONUP || lparam == WM_LBUTTONDBLCLK) {
      ShowWindow(hwnd, SW_RESTORE);
      SetForegroundWindow(hwnd);
      return 0;
    } else if (lparam == WM_RBUTTONUP) {
      ShowTrayContextMenu(hwnd);
      return 0;
    }
  }

  // Minimize to tray on window close when enabled
  if (message == WM_CLOSE && minimize_to_tray_ && !force_quit_) {
    ShowWindow(hwnd, SW_HIDE);
    return 0;
  }

  // Give Flutter, including plugins, an opportunity to handle window messages.
  if (flutter_controller_) {
    std::optional<LRESULT> result =
        flutter_controller_->HandleTopLevelWindowProc(hwnd, message, wparam,
                                                      lparam);
    if (result) {
      return *result;
    }
  }

  switch (message) {
    case WM_FONTCHANGE:
      flutter_controller_->engine()->ReloadSystemFonts();
      break;
  }

  return Win32Window::MessageHandler(hwnd, message, wparam, lparam);
}

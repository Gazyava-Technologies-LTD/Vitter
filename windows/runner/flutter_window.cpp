#include "flutter_window.h"

#include <wincodec.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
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

float DistToSegment(float px, float py, float ax, float ay, float bx, float by) {
  float vx = bx - ax;
  float vy = by - ay;
  float wx = px - ax;
  float wy = py - ay;
  float len2 = vx * vx + vy * vy;
  float t = len2 > 1e-6f ? std::clamp((wx * vx + wy * vy) / len2, 0.0f, 1.0f) : 0.0f;
  float dx = px - (ax + t * vx);
  float dy = py - (ay + t * vy);
  return std::sqrt(dx * dx + dy * dy);
}

HICON CreateVitterPlusIcon(int size, uint32_t bg_argb, uint32_t fg_argb) {
  BITMAPV5HEADER bi{};
  bi.bV5Size = sizeof(BITMAPV5HEADER);
  bi.bV5Width = size;
  bi.bV5Height = -size;  // top-down
  bi.bV5Planes = 1;
  bi.bV5BitCount = 32;
  bi.bV5Compression = BI_BITFIELDS;
  bi.bV5RedMask = 0x00FF0000;
  bi.bV5GreenMask = 0x0000FF00;
  bi.bV5BlueMask = 0x000000FF;
  bi.bV5AlphaMask = 0xFF000000;

  void* bits = nullptr;
  HDC hdc = GetDC(nullptr);
  HBITMAP color_bmp = CreateDIBSection(
      hdc, reinterpret_cast<BITMAPINFO*>(&bi), DIB_RGB_COLORS, &bits, nullptr, 0);
  ReleaseDC(nullptr, hdc);
  if (!color_bmp || !bits) {
    if (color_bmp) DeleteObject(color_bmp);
    return nullptr;
  }

  auto* pixels = static_cast<uint32_t*>(bits);
  const float bg_r = static_cast<float>((bg_argb >> 16) & 0xFF);
  const float bg_g = static_cast<float>((bg_argb >> 8) & 0xFF);
  const float bg_b = static_cast<float>(bg_argb & 0xFF);
  const float fg_r = static_cast<float>((fg_argb >> 16) & 0xFF);
  const float fg_g = static_cast<float>((fg_argb >> 8) & 0xFF);
  const float fg_b = static_cast<float>(fg_argb & 0xFF);

  const float half = size * 0.5f;
  const float pad = size * 0.06f;
  const float box_half = half - pad;
  const float radius = size * 0.24f;
  const float stroke = size * 0.085f;

  // "V" glyph control points in pixel space
  const float ax = size * 0.27f, ay = size * 0.28f;
  const float bx = size * 0.50f, by = size * 0.74f;
  const float cx = size * 0.73f, cy = size * 0.28f;

  for (int y = 0; y < size; ++y) {
    const float py = y + 0.5f;
    const float gy = static_cast<float>(y) / static_cast<float>(size);
    // Subtle top-to-bottom highlight/shade for depth
    const float shade = 1.08f - 0.16f * gy;
    for (int x = 0; x < size; ++x) {
      const float px = x + 0.5f;
      // Rounded-rect SDF
      const float qx = std::fabs(px - half) - (box_half - radius);
      const float qy = std::fabs(py - half) - (box_half - radius);
      const float out_x = std::max(qx, 0.0f);
      const float out_y = std::max(qy, 0.0f);
      const float sdf_bg =
          std::sqrt(out_x * out_x + out_y * out_y) +
          std::min(std::max(qx, qy), 0.0f) - radius;
      const float alpha_bg = std::clamp(0.5f - sdf_bg, 0.0f, 1.0f);

      if (alpha_bg <= 0.001f) {
        pixels[y * size + x] = 0;
        continue;
      }

      const float d1 = DistToSegment(px, py, ax, ay, bx, by);
      const float d2 = DistToSegment(px, py, bx, by, cx, cy);
      const float d_glyph = std::min(d1, d2) - stroke;
      const float alpha_fg = std::clamp(0.5f - d_glyph, 0.0f, 1.0f);

      const float r_bg = std::clamp(bg_r * shade, 0.0f, 255.0f);
      const float g_bg = std::clamp(bg_g * shade, 0.0f, 255.0f);
      const float b_bg = std::clamp(bg_b * shade, 0.0f, 255.0f);

      const float r = r_bg * (1.0f - alpha_fg) + fg_r * alpha_fg;
      const float g = g_bg * (1.0f - alpha_fg) + fg_g * alpha_fg;
      const float b = b_bg * (1.0f - alpha_fg) + fg_b * alpha_fg;

      const uint32_t a8 = static_cast<uint32_t>(std::round(alpha_bg * 255.0f));
      const uint32_t r8 = static_cast<uint32_t>(std::round(r));
      const uint32_t g8 = static_cast<uint32_t>(std::round(g));
      const uint32_t b8 = static_cast<uint32_t>(std::round(b));
      pixels[y * size + x] = (a8 << 24) | (r8 << 16) | (g8 << 8) | b8;
    }
  }

  HBITMAP mask_bmp = CreateBitmap(size, size, 1, 1, nullptr);
  ICONINFO ii{};
  ii.fIcon = TRUE;
  ii.hbmMask = mask_bmp;
  ii.hbmColor = color_bmp;
  HICON icon = CreateIconIndirect(&ii);
  DeleteObject(mask_bmp);
  DeleteObject(color_bmp);
  return icon;
}

HICON CreateCircularAvatarIcon(const std::wstring& path, int size) {
  if (path.empty() || size <= 0) return nullptr;

  IWICImagingFactory* factory = nullptr;
  HRESULT hr = CoCreateInstance(CLSID_WICImagingFactory, nullptr,
                                CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&factory));
  if (FAILED(hr) || !factory) return nullptr;

  IWICBitmapDecoder* decoder = nullptr;
  IWICBitmapFrameDecode* frame = nullptr;
  IWICBitmapClipper* clipper = nullptr;
  IWICBitmapScaler* scaler = nullptr;
  IWICFormatConverter* converter = nullptr;
  HICON result = nullptr;

  do {
    hr = factory->CreateDecoderFromFilename(
        path.c_str(), nullptr, GENERIC_READ, WICDecodeMetadataCacheOnLoad,
        &decoder);
    if (FAILED(hr) || !decoder) break;

    hr = decoder->GetFrame(0, &frame);
    if (FAILED(hr) || !frame) break;

    UINT w = 0, h = 0;
    if (FAILED(frame->GetSize(&w, &h)) || w == 0 || h == 0) break;

    UINT side = std::min(w, h);
    WICRect crop{};
    crop.X = static_cast<INT>((w - side) / 2);
    crop.Y = static_cast<INT>((h - side) / 2);
    crop.Width = static_cast<INT>(side);
    crop.Height = static_cast<INT>(side);

    hr = factory->CreateBitmapClipper(&clipper);
    if (FAILED(hr) || !clipper) break;
    if (FAILED(clipper->Initialize(frame, &crop))) break;

    hr = factory->CreateBitmapScaler(&scaler);
    if (FAILED(hr) || !scaler) break;
    if (FAILED(scaler->Initialize(clipper, static_cast<UINT>(size),
                                  static_cast<UINT>(size),
                                  WICBitmapInterpolationModeFant))) {
      break;
    }

    hr = factory->CreateFormatConverter(&converter);
    if (FAILED(hr) || !converter) break;
    if (FAILED(converter->Initialize(scaler, GUID_WICPixelFormat32bppBGRA,
                                     WICBitmapDitherTypeNone, nullptr, 0.0,
                                     WICBitmapPaletteTypeCustom))) {
      break;
    }

    BITMAPV5HEADER bi{};
    bi.bV5Size = sizeof(BITMAPV5HEADER);
    bi.bV5Width = size;
    bi.bV5Height = -size;  // top-down
    bi.bV5Planes = 1;
    bi.bV5BitCount = 32;
    bi.bV5Compression = BI_BITFIELDS;
    bi.bV5RedMask = 0x00FF0000;
    bi.bV5GreenMask = 0x0000FF00;
    bi.bV5BlueMask = 0x000000FF;
    bi.bV5AlphaMask = 0xFF000000;

    void* bits = nullptr;
    HDC hdc = GetDC(nullptr);
    HBITMAP color_bmp = CreateDIBSection(
        hdc, reinterpret_cast<BITMAPINFO*>(&bi), DIB_RGB_COLORS, &bits, nullptr,
        0);
    ReleaseDC(nullptr, hdc);
    if (!color_bmp || !bits) {
      if (color_bmp) DeleteObject(color_bmp);
      break;
    }

    const UINT stride = static_cast<UINT>(size) * 4;
    const UINT buf_size = stride * static_cast<UINT>(size);
    if (FAILED(converter->CopyPixels(nullptr, stride, buf_size,
                                     static_cast<BYTE*>(bits)))) {
      DeleteObject(color_bmp);
      break;
    }

    // Apply anti-aliased circular mask
    auto* pixels = static_cast<uint32_t*>(bits);
    const float half = size * 0.5f;
    const float radius = half - 1.0f;
    for (int y = 0; y < size; ++y) {
      const float dy = (y + 0.5f) - half;
      for (int x = 0; x < size; ++x) {
        const float dx = (x + 0.5f) - half;
        const float dist = std::sqrt(dx * dx + dy * dy);
        const float mask = std::clamp(radius - dist + 0.5f, 0.0f, 1.0f);
        uint32_t px = pixels[y * size + x];
        if (mask <= 0.001f) {
          pixels[y * size + x] = 0;
        } else {
          uint32_t orig_a = (px >> 24) & 0xFF;
          uint32_t new_a =
              static_cast<uint32_t>(std::round(orig_a * mask));
          pixels[y * size + x] = (px & 0x00FFFFFF) | (new_a << 24);
        }
      }
    }

    HBITMAP mask_bmp = CreateBitmap(size, size, 1, 1, nullptr);
    ICONINFO ii{};
    ii.fIcon = TRUE;
    ii.hbmMask = mask_bmp;
    ii.hbmColor = color_bmp;
    result = CreateIconIndirect(&ii);
    DeleteObject(mask_bmp);
    DeleteObject(color_bmp);
  } while (false);

  if (converter) converter->Release();
  if (scaler) scaler->Release();
  if (clipper) clipper->Release();
  if (frame) frame->Release();
  if (decoder) decoder->Release();
  factory->Release();
  return result;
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
        } else if (method == "setAppIconColor") {
          if (const auto* map =
                  std::get_if<flutter::EncodableMap>(call.arguments())) {
            uint32_t bg = 0xFF7360F2;
            uint32_t fg = 0xFFFFFFFF;
            auto read_u32 = [&](const char* key, uint32_t& out) {
              auto it = map->find(flutter::EncodableValue(key));
              if (it == map->end()) return;
              if (const auto* v32 = std::get_if<int32_t>(&it->second)) {
                out = static_cast<uint32_t>(*v32);
              } else if (const auto* v64 = std::get_if<int64_t>(&it->second)) {
                out = static_cast<uint32_t>(*v64);
              }
            };
            read_u32("bg", bg);
            read_u32("fg", fg);
            ApplyCustomAppIcon(bg, fg);
          }
          result->Success();
        } else if (method == "showNotification") {
          if (const auto* map =
                  std::get_if<flutter::EncodableMap>(call.arguments())) {
            std::string title = "Vitter";
            std::string body;
            std::string avatar_path;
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
            auto it_a = map->find(flutter::EncodableValue("avatarPath"));
            if (it_a != map->end()) {
              if (const auto* s = std::get_if<std::string>(&it_a->second)) {
                avatar_path = *s;
              }
            }
            auto it_s = map->find(flutter::EncodableValue("sound"));
            if (it_s != map->end()) {
              if (const auto* b = std::get_if<bool>(&it_s->second)) {
                sound = *b;
              }
            }
            ShowTrayNotification(Utf8ToWide(title), Utf8ToWide(body),
                                 Utf8ToWide(avatar_path), sound);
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
                                         const std::wstring& avatar_path,
                                         bool play_sound) {
  if (!tray_icon_added_) return;

  HICON balloon_icon = CreateCircularAvatarIcon(avatar_path, 64);
  if (balloon_icon) {
    if (custom_balloon_icon_) {
      DestroyIcon(custom_balloon_icon_);
    }
    custom_balloon_icon_ = balloon_icon;
  }

  HICON chosen_icon =
      balloon_icon ? balloon_icon
                   : (custom_icon_big_ ? custom_icon_big_ : tray_icon_.hIcon);

  tray_icon_.uFlags = NIF_INFO;
  tray_icon_.dwInfoFlags =
      (chosen_icon ? (NIIF_USER | NIIF_LARGE_ICON) : NIIF_NONE) |
      (play_sound ? 0 : NIIF_NOSOUND);
  tray_icon_.hBalloonIcon = chosen_icon;
  CopyTruncated(tray_icon_.szInfoTitle, _countof(tray_icon_.szInfoTitle),
                title.empty() ? L"Vitter" : title);
  CopyTruncated(tray_icon_.szInfo, _countof(tray_icon_.szInfo), body);
  Shell_NotifyIconW(NIM_MODIFY, &tray_icon_);
  if (play_sound) {
    MessageBeep(MB_OK);
  }
}

void FlutterWindow::ApplyCustomAppIcon(uint32_t bg_argb, uint32_t fg_argb) {
  HICON new_big = CreateVitterPlusIcon(64, bg_argb, fg_argb);
  HICON new_small = CreateVitterPlusIcon(32, bg_argb, fg_argb);
  if (!new_big || !new_small) {
    if (new_big) DestroyIcon(new_big);
    if (new_small) DestroyIcon(new_small);
    return;
  }

  HWND hwnd = GetHandle();
  if (hwnd) {
    SendMessageW(hwnd, WM_SETICON, ICON_BIG, reinterpret_cast<LPARAM>(new_big));
    SendMessageW(hwnd, WM_SETICON, ICON_SMALL,
                 reinterpret_cast<LPARAM>(new_small));
  }
  if (tray_icon_added_) {
    tray_icon_.uFlags = NIF_ICON;
    tray_icon_.hIcon = new_small;
    Shell_NotifyIconW(NIM_MODIFY, &tray_icon_);
  }

  DestroyCustomIcons();
  custom_icon_big_ = new_big;
  custom_icon_small_ = new_small;
}

void FlutterWindow::DestroyCustomIcons() {
  if (custom_icon_big_) {
    DestroyIcon(custom_icon_big_);
    custom_icon_big_ = nullptr;
  }
  if (custom_icon_small_) {
    DestroyIcon(custom_icon_small_);
    custom_icon_small_ = nullptr;
  }
  if (custom_balloon_icon_) {
    DestroyIcon(custom_balloon_icon_);
    custom_balloon_icon_ = nullptr;
  }
}

void FlutterWindow::OnDestroy() {
  RemoveTrayIcon();
  DestroyCustomIcons();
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

#include "my_application.h"

#include <flutter_linux/flutter_linux.h>
#ifdef GDK_WINDOWING_X11
#include <gdk/gdkx.h>
#endif

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <string>
#include <vector>

#include "flutter/generated_plugin_registrant.h"

namespace {

float SegmentDistance(float px, float py, float ax, float ay, float bx,
                      float by) {
  const float vx = bx - ax;
  const float vy = by - ay;
  const float wx = px - ax;
  const float wy = py - ay;
  const float len2 = vx * vx + vy * vy;
  const float t =
      len2 > 1e-6f ? std::clamp((wx * vx + wy * vy) / len2, 0.0f, 1.0f) : 0.0f;
  const float dx = px - (ax + t * vx);
  const float dy = py - (ay + t * vy);
  return std::sqrt(dx * dx + dy * dy);
}

GdkPixbuf* CreateVitterIconPixbuf(int size, uint32_t bg_argb,
                                  uint32_t fg_argb) {
  GdkPixbuf* pixbuf = gdk_pixbuf_new(GDK_COLORSPACE_RGB, TRUE, 8, size, size);
  if (!pixbuf) return nullptr;

  guchar* pixels = gdk_pixbuf_get_pixels(pixbuf);
  const int rowstride = gdk_pixbuf_get_rowstride(pixbuf);
  const int n_channels = gdk_pixbuf_get_n_channels(pixbuf);

  const float bg_r = static_cast<float>((bg_argb >> 16) & 0xFF);
  const float bg_g = static_cast<float>((bg_argb >> 8) & 0xFF);
  const float bg_b = static_cast<float>(bg_argb & 0xFF);
  const float fg_r = static_cast<float>((fg_argb >> 16) & 0xFF);
  const float fg_g = static_cast<float>((fg_argb >> 8) & 0xFF);
  const float fg_b = static_cast<float>(fg_argb & 0xFF);

  const float s = static_cast<float>(size);
  const float half = s * 0.5f;
  const float pad = s * 0.06f;
  const float box_half = half - pad;
  const float corner_r = s * 0.24f;
  const float stroke_half = s * 0.088f;

  const float ax = s * 0.28f;
  const float ay = s * 0.30f;
  const float mx = s * 0.50f;
  const float my = s * 0.72f;
  const float bx = s * 0.72f;
  const float by = s * 0.30f;

  for (int y = 0; y < size; ++y) {
    guchar* row = pixels + y * rowstride;
    const float py = y + 0.5f;
    const float ry = std::abs(py - half) - (box_half - corner_r);
    for (int x = 0; x < size; ++x) {
      const float px = x + 0.5f;
      const float rx = std::abs(px - half) - (box_half - corner_r);
      const float qx = std::max(rx, 0.0f);
      const float qy = std::max(ry, 0.0f);
      const float sd_bg = std::sqrt(qx * qx + qy * qy) +
                          std::min(std::max(rx, ry), 0.0f) - corner_r;
      const float bg_alpha = std::clamp(0.5f - sd_bg, 0.0f, 1.0f);

      guchar* p = row + x * n_channels;
      if (bg_alpha <= 0.001f) {
        p[0] = 0;
        p[1] = 0;
        p[2] = 0;
        p[3] = 0;
        continue;
      }

      const float d1 = SegmentDistance(px, py, ax, ay, mx, my);
      const float d2 = SegmentDistance(px, py, mx, my, bx, by);
      const float dv = std::min(d1, d2) - stroke_half;
      const float fg_alpha = std::clamp(0.5f - dv, 0.0f, 1.0f);

      const float out_r = bg_r * (1.0f - fg_alpha) + fg_r * fg_alpha;
      const float out_g = bg_g * (1.0f - fg_alpha) + fg_g * fg_alpha;
      const float out_b = bg_b * (1.0f - fg_alpha) + fg_b * fg_alpha;

      p[0] = static_cast<guchar>(std::round(out_r));
      p[1] = static_cast<guchar>(std::round(out_g));
      p[2] = static_cast<guchar>(std::round(out_b));
      p[3] = static_cast<guchar>(std::round(bg_alpha * 255.0f));
    }
  }
  return pixbuf;
}

GdkPixbuf* LoadCircularAvatarPixbuf(const std::string& path, int size) {
  if (path.empty()) return nullptr;
  g_autoptr(GError) error = nullptr;
  GdkPixbuf* raw = gdk_pixbuf_new_from_file(path.c_str(), &error);
  if (!raw) return nullptr;

  const int w = gdk_pixbuf_get_width(raw);
  const int h = gdk_pixbuf_get_height(raw);
  const int side = std::min(w, h);
  if (side <= 0) {
    g_object_unref(raw);
    return nullptr;
  }

  GdkPixbuf* cropped = gdk_pixbuf_new_subpixbuf(raw, (w - side) / 2,
                                                (h - side) / 2, side, side);
  GdkPixbuf* scaled =
      gdk_pixbuf_scale_simple(cropped, size, size, GDK_INTERP_BILINEAR);
  g_object_unref(cropped);
  g_object_unref(raw);
  if (!scaled) return nullptr;

  GdkPixbuf* rgba = gdk_pixbuf_add_alpha(scaled, FALSE, 0, 0, 0);
  g_object_unref(scaled);
  if (!rgba) return nullptr;

  guchar* pixels = gdk_pixbuf_get_pixels(rgba);
  const int rowstride = gdk_pixbuf_get_rowstride(rgba);
  const int n_channels = gdk_pixbuf_get_n_channels(rgba);
  const float half = size * 0.5f;
  const float radius = half - 1.0f;

  for (int y = 0; y < size; ++y) {
    guchar* row = pixels + y * rowstride;
    const float dy = (y + 0.5f) - half;
    for (int x = 0; x < size; ++x) {
      const float dx = (x + 0.5f) - half;
      const float mask =
          std::clamp(radius - std::sqrt(dx * dx + dy * dy) + 0.5f, 0.0f, 1.0f);
      guchar* p = row + x * n_channels;
      p[3] = static_cast<guchar>(std::round(p[3] * mask));
    }
  }
  return rgba;
}

uint32_t ReadUint32Arg(FlValue* map, const char* key, uint32_t fallback) {
  FlValue* val = fl_value_lookup_string(map, key);
  if (!val || fl_value_get_type(val) != FL_VALUE_TYPE_INT) return fallback;
  return static_cast<uint32_t>(fl_value_get_int(val));
}

std::string ReadStringArg(FlValue* map, const char* key,
                          const char* fallback = "") {
  FlValue* val = fl_value_lookup_string(map, key);
  if (!val || fl_value_get_type(val) != FL_VALUE_TYPE_STRING) return fallback;
  const char* s = fl_value_get_string(val);
  return s ? std::string(s) : std::string(fallback);
}

}  // namespace

struct _MyApplication {
  GtkApplication parent_instance;
  char** dart_entrypoint_arguments;
  GtkWindow* window;
  FlMethodChannel* desktop_channel;
  gboolean minimize_to_tray;
  gboolean force_quit;
  G_GNUC_BEGIN_IGNORE_DEPRECATIONS
  GtkStatusIcon* status_icon;
  G_GNUC_END_IGNORE_DEPRECATIONS
};

G_DEFINE_TYPE(MyApplication, my_application, GTK_TYPE_APPLICATION)

static void show_main_window(MyApplication* self) {
  if (!self->window) return;
  gtk_widget_show(GTK_WIDGET(self->window));
  gtk_window_deiconify(self->window);
  gtk_window_present(self->window);
}

static void quit_application(MyApplication* self) {
  self->force_quit = TRUE;
  G_GNUC_BEGIN_IGNORE_DEPRECATIONS
  if (self->status_icon) {
    gtk_status_icon_set_visible(self->status_icon, FALSE);
  }
  G_GNUC_END_IGNORE_DEPRECATIONS
  g_application_quit(G_APPLICATION(self));
}

static void apply_custom_app_icon(MyApplication* self, uint32_t bg_argb,
                                  uint32_t fg_argb) {
  g_autoptr(GdkPixbuf) win_icon = CreateVitterIconPixbuf(64, bg_argb, fg_argb);
  if (win_icon && self->window) {
    gtk_window_set_icon(self->window, win_icon);
  }
  G_GNUC_BEGIN_IGNORE_DEPRECATIONS
  if (self->status_icon) {
    g_autoptr(GdkPixbuf) tray_icon =
        CreateVitterIconPixbuf(32, bg_argb, fg_argb);
    if (tray_icon) {
      gtk_status_icon_set_from_pixbuf(self->status_icon, tray_icon);
    }
  }
  G_GNUC_END_IGNORE_DEPRECATIONS
}

static gboolean on_window_delete_event(GtkWidget* widget, GdkEvent* event,
                                       gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  if (self->minimize_to_tray && !self->force_quit) {
    gtk_widget_hide(widget);
    return TRUE;
  }
  return FALSE;
}

static void on_tray_activate(gpointer /*status_icon*/, gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  if (self->window && gtk_widget_get_visible(GTK_WIDGET(self->window))) {
    gtk_window_present(self->window);
  } else {
    show_main_window(self);
  }
}

static void on_tray_open_item(GtkMenuItem* /*item*/, gpointer user_data) {
  show_main_window(MY_APPLICATION(user_data));
}

static void on_tray_quit_item(GtkMenuItem* /*item*/, gpointer user_data) {
  quit_application(MY_APPLICATION(user_data));
}

static void on_tray_popup_menu(gpointer status_icon, guint button,
                               guint activate_time, gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  GtkWidget* menu = gtk_menu_new();
  GtkWidget* open_item = gtk_menu_item_new_with_label("Open Vitter");
  GtkWidget* sep = gtk_separator_menu_item_new();
  GtkWidget* quit_item = gtk_menu_item_new_with_label("Quit");

  g_signal_connect(open_item, "activate", G_CALLBACK(on_tray_open_item), self);
  g_signal_connect(quit_item, "activate", G_CALLBACK(on_tray_quit_item), self);

  gtk_menu_shell_append(GTK_MENU_SHELL(menu), open_item);
  gtk_menu_shell_append(GTK_MENU_SHELL(menu), sep);
  gtk_menu_shell_append(GTK_MENU_SHELL(menu), quit_item);
  gtk_widget_show_all(menu);

  G_GNUC_BEGIN_IGNORE_DEPRECATIONS
  gtk_menu_popup(GTK_MENU(menu), nullptr, nullptr, gtk_status_icon_position_menu,
                 status_icon, button, activate_time);
  G_GNUC_END_IGNORE_DEPRECATIONS
}

static void on_drag_data_received(GtkWidget* /*widget*/,
                                  GdkDragContext* context, gint /*x*/,
                                  gint /*y*/, GtkSelectionData* selection_data,
                                  guint /*info*/, guint time,
                                  gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  gchar** uris = gtk_selection_data_get_uris(selection_data);
  gboolean success = FALSE;
  if (uris && self->desktop_channel) {
    g_autoptr(FlValue) list = fl_value_new_list();
    for (int i = 0; uris[i] != nullptr; ++i) {
      g_autofree gchar* path = g_filename_from_uri(uris[i], nullptr, nullptr);
      if (path && path[0] != '\0') {
        fl_value_append_take(list, fl_value_new_string(path));
      }
    }
    if (fl_value_get_length(list) > 0) {
      fl_method_channel_invoke_method(self->desktop_channel, "filesDropped",
                                      list, nullptr, nullptr, nullptr);
      success = TRUE;
    }
    g_strfreev(uris);
  }
  gtk_drag_finish(context, success, FALSE, time);
}

static void desktop_method_call_cb(FlMethodChannel* /*channel*/,
                                   FlMethodCall* method_call,
                                   gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  const gchar* method = fl_method_call_get_name(method_call);
  FlValue* args = fl_method_call_get_args(method_call);

  g_autoptr(FlMethodResponse) response = nullptr;

  if (g_strcmp0(method, "setMinimizeToTray") == 0) {
    if (args && fl_value_get_type(args) == FL_VALUE_TYPE_BOOL) {
      self->minimize_to_tray = fl_value_get_bool(args);
    }
    response = FL_METHOD_RESPONSE(fl_method_success_response_new(nullptr));
  } else if (g_strcmp0(method, "setAppIconColor") == 0) {
    if (args && fl_value_get_type(args) == FL_VALUE_TYPE_MAP) {
      const uint32_t bg = ReadUint32Arg(args, "bg", 0xFF7360F2);
      const uint32_t fg = ReadUint32Arg(args, "fg", 0xFFFFFFFF);
      apply_custom_app_icon(self, bg, fg);
    }
    response = FL_METHOD_RESPONSE(fl_method_success_response_new(nullptr));
  } else if (g_strcmp0(method, "showNotification") == 0) {
    if (args && fl_value_get_type(args) == FL_VALUE_TYPE_MAP) {
      const std::string title = ReadStringArg(args, "title", "Vitter");
      const std::string body = ReadStringArg(args, "body", "");
      const std::string avatar_path = ReadStringArg(args, "avatarPath", "");
      const GApplicationFlags flags =
          g_application_get_flags(G_APPLICATION(self));
      if (!body.empty() && !(flags & G_APPLICATION_NON_UNIQUE)) {
        g_autoptr(GNotification) notif = g_notification_new(title.c_str());
        g_notification_set_body(notif, body.c_str());
        g_autoptr(GdkPixbuf) avatar = LoadCircularAvatarPixbuf(avatar_path, 96);
        if (avatar) {
          g_notification_set_icon(notif, G_ICON(avatar));
        }
        g_application_send_notification(G_APPLICATION(self), "vitter-message",
                                        notif);
        response = FL_METHOD_RESPONSE(fl_method_success_response_new(nullptr));
      } else {
        response = FL_METHOD_RESPONSE(fl_method_error_response_new(
            "UNAVAILABLE", "GNotification unavailable", nullptr));
      }
    } else {
      response = FL_METHOD_RESPONSE(fl_method_success_response_new(nullptr));
    }
  } else if (g_strcmp0(method, "quitApp") == 0) {
    response = FL_METHOD_RESPONSE(fl_method_success_response_new(nullptr));
    fl_method_call_respond(method_call, response, nullptr);
    quit_application(self);
    return;
  } else {
    response = FL_METHOD_RESPONSE(fl_method_not_implemented_response_new());
  }

  fl_method_call_respond(method_call, response, nullptr);
}

// Called when first Flutter frame received.
static void first_frame_cb(MyApplication* self, FlView* view) {
  gtk_widget_show(gtk_widget_get_toplevel(GTK_WIDGET(view)));
}

// Implements GApplication::activate.
static void my_application_activate(GApplication* application) {
  MyApplication* self = MY_APPLICATION(application);
  if (self->window != nullptr) {
    show_main_window(self);
    return;
  }

  GtkWindow* window =
      GTK_WINDOW(gtk_application_window_new(GTK_APPLICATION(application)));
  self->window = window;

  // Use a header bar when running in GNOME as this is the common style used
  // by applications and is the setup most users will be using (e.g. Ubuntu
  // desktop).
  gboolean use_header_bar = TRUE;
#ifdef GDK_WINDOWING_X11
  GdkScreen* screen = gtk_window_get_screen(window);
  if (GDK_IS_X11_SCREEN(screen)) {
    const gchar* wm_name = gdk_x11_screen_get_window_manager_name(screen);
    if (g_strcmp0(wm_name, "GNOME Shell") != 0) {
      use_header_bar = FALSE;
    }
  }
#endif
  if (use_header_bar) {
    GtkHeaderBar* header_bar = GTK_HEADER_BAR(gtk_header_bar_new());
    gtk_widget_show(GTK_WIDGET(header_bar));
    gtk_header_bar_set_title(header_bar, "Vitter");
    gtk_header_bar_set_show_close_button(header_bar, TRUE);
    gtk_window_set_titlebar(window, GTK_WIDGET(header_bar));
  } else {
    gtk_window_set_title(window, "Vitter");
  }

  gtk_window_set_default_size(window, 1280, 720);

  g_autoptr(FlDartProject) project = fl_dart_project_new();
  fl_dart_project_set_dart_entrypoint_arguments(
      project, self->dart_entrypoint_arguments);

  FlView* view = fl_view_new(project);
  GdkRGBA background_color;
  gdk_rgba_parse(&background_color, "#111116");
  fl_view_set_background_color(view, &background_color);
  gtk_widget_show(GTK_WIDGET(view));
  gtk_container_add(GTK_CONTAINER(window), GTK_WIDGET(view));

  g_signal_connect_swapped(view, "first-frame", G_CALLBACK(first_frame_cb),
                           self);
  g_signal_connect(window, "delete-event", G_CALLBACK(on_window_delete_event),
                   self);

  // Enable OS file drag-and-drop onto the window and Flutter view
  static GtkTargetEntry drop_targets[] = {
      {const_cast<gchar*>("text/uri-list"), 0, 0},
  };
  gtk_drag_dest_set(GTK_WIDGET(window), GTK_DEST_DEFAULT_ALL, drop_targets, 1,
                    GDK_ACTION_COPY);
  gtk_drag_dest_set(GTK_WIDGET(view), GTK_DEST_DEFAULT_ALL, drop_targets, 1,
                    GDK_ACTION_COPY);
  g_signal_connect(window, "drag-data-received",
                   G_CALLBACK(on_drag_data_received), self);
  g_signal_connect(view, "drag-data-received",
                   G_CALLBACK(on_drag_data_received), self);

  // Set up system tray icon (GTK3 status icon) and default Vitter icon
  G_GNUC_BEGIN_IGNORE_DEPRECATIONS
  self->status_icon = gtk_status_icon_new();
  gtk_status_icon_set_tooltip_text(self->status_icon, "Vitter");
  gtk_status_icon_set_visible(self->status_icon, TRUE);
  g_signal_connect(self->status_icon, "activate", G_CALLBACK(on_tray_activate),
                   self);
  g_signal_connect(self->status_icon, "popup-menu",
                   G_CALLBACK(on_tray_popup_menu), self);
  G_GNUC_END_IGNORE_DEPRECATIONS
  apply_custom_app_icon(self, 0xFF7360F2, 0xFFFFFFFF);

  gtk_widget_realize(GTK_WIDGET(view));

  fl_register_plugins(FL_PLUGIN_REGISTRY(view));

  // Register MethodChannel("vitter/desktop")
  FlEngine* engine = fl_view_get_engine(view);
  FlBinaryMessenger* messenger = fl_engine_get_binary_messenger(engine);
  g_autoptr(FlStandardMethodCodec) codec = fl_standard_method_codec_new();
  self->desktop_channel = fl_method_channel_new(
      messenger, "vitter/desktop", FL_METHOD_CODEC(codec));
  fl_method_channel_set_method_call_handler(
      self->desktop_channel, desktop_method_call_cb, self, nullptr);

  gtk_widget_grab_focus(GTK_WIDGET(view));
}

// Implements GApplication::local_command_line.
static gboolean my_application_local_command_line(GApplication* application,
                                                  gchar*** arguments,
                                                  int* exit_status) {
  MyApplication* self = MY_APPLICATION(application);
  // Strip out the first argument as it is the binary name.
  self->dart_entrypoint_arguments = g_strdupv(*arguments + 1);

  g_autoptr(GError) error = nullptr;
  if (!g_application_register(application, nullptr, &error)) {
    g_warning("Failed to register: %s", error->message);
    *exit_status = 1;
    return TRUE;
  }

  g_application_activate(application);
  *exit_status = 0;

  return TRUE;
}

// Implements GApplication::startup.
static void my_application_startup(GApplication* application) {
  G_APPLICATION_CLASS(my_application_parent_class)->startup(application);
}

// Implements GApplication::shutdown.
static void my_application_shutdown(GApplication* application) {
  G_APPLICATION_CLASS(my_application_parent_class)->shutdown(application);
}

// Implements GObject::dispose.
static void my_application_dispose(GObject* object) {
  MyApplication* self = MY_APPLICATION(object);
  g_clear_pointer(&self->dart_entrypoint_arguments, g_strfreev);
  g_clear_object(&self->desktop_channel);
  G_GNUC_BEGIN_IGNORE_DEPRECATIONS
  g_clear_object(&self->status_icon);
  G_GNUC_END_IGNORE_DEPRECATIONS
  self->window = nullptr;
  G_OBJECT_CLASS(my_application_parent_class)->dispose(object);
}

static void my_application_class_init(MyApplicationClass* klass) {
  G_APPLICATION_CLASS(klass)->activate = my_application_activate;
  G_APPLICATION_CLASS(klass)->local_command_line =
      my_application_local_command_line;
  G_APPLICATION_CLASS(klass)->startup = my_application_startup;
  G_APPLICATION_CLASS(klass)->shutdown = my_application_shutdown;
  G_OBJECT_CLASS(klass)->dispose = my_application_dispose;
}

static void my_application_init(MyApplication* self) {
  self->window = nullptr;
  self->desktop_channel = nullptr;
  self->minimize_to_tray = FALSE;
  self->force_quit = FALSE;
  self->status_icon = nullptr;
}

MyApplication* my_application_new() {
  g_set_prgname(APPLICATION_ID);

  G_GNUC_BEGIN_IGNORE_DEPRECATIONS
  return MY_APPLICATION(g_object_new(my_application_get_type(),
                                     "application-id", APPLICATION_ID, "flags",
                                     G_APPLICATION_FLAGS_NONE, nullptr));
  G_GNUC_END_IGNORE_DEPRECATIONS
}

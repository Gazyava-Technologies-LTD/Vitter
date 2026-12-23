#include "my_application.h"

#include <flutter_linux/flutter_linux.h>
#ifdef GDK_WINDOWING_X11
#include <gdk/gdkx.h>
#endif

#include <algorithm>
#include <cctype>
#include <cmath>
#include <cstdint>
#include <string>
#include <vector>

#include "flutter/generated_plugin_registrant.h"

namespace {

constexpr const char* kSniObjectPath = "/StatusNotifierItem";
constexpr const char* kMenuObjectPath = "/MenuBar";
constexpr const char* kSniWatcherBus = "org.kde.StatusNotifierWatcher";
constexpr const char* kSniWatcherPath = "/StatusNotifierWatcher";
constexpr const char* kSniWatcherIface = "org.kde.StatusNotifierWatcher";
constexpr const char* kSniIface = "org.kde.StatusNotifierItem";
constexpr const char* kDbusMenuIface = "com.canonical.dbusmenu";
constexpr const char* kFdoNotifBus = "org.freedesktop.Notifications";
constexpr const char* kFdoNotifPath = "/org/freedesktop/Notifications";
constexpr const char* kFdoNotifIface = "org.freedesktop.Notifications";

const char* kSniIntrospectionXml = R"XML(
<node>
  <interface name="org.kde.StatusNotifierItem">
    <property name="Category" type="s" access="read"/>
    <property name="Id" type="s" access="read"/>
    <property name="Title" type="s" access="read"/>
    <property name="Status" type="s" access="read"/>
    <property name="WindowId" type="i" access="read"/>
    <property name="IconName" type="s" access="read"/>
    <property name="IconPixmap" type="a(iiay)" access="read"/>
    <property name="OverlayIconName" type="s" access="read"/>
    <property name="OverlayIconPixmap" type="a(iiay)" access="read"/>
    <property name="AttentionIconName" type="s" access="read"/>
    <property name="AttentionIconPixmap" type="a(iiay)" access="read"/>
    <property name="AttentionMovieName" type="s" access="read"/>
    <property name="ToolTip" type="(sa(iiay)ss)" access="read"/>
    <property name="ItemIsMenu" type="b" access="read"/>
    <property name="Menu" type="o" access="read"/>
    <method name="ContextMenu">
      <arg name="x" type="i" direction="in"/>
      <arg name="y" type="i" direction="in"/>
    </method>
    <method name="Activate">
      <arg name="x" type="i" direction="in"/>
      <arg name="y" type="i" direction="in"/>
    </method>
    <method name="SecondaryActivate">
      <arg name="x" type="i" direction="in"/>
      <arg name="y" type="i" direction="in"/>
    </method>
    <method name="Scroll">
      <arg name="delta" type="i" direction="in"/>
      <arg name="orientation" type="s" direction="in"/>
    </method>
    <signal name="NewTitle"/>
    <signal name="NewIcon"/>
    <signal name="NewAttentionIcon"/>
    <signal name="NewOverlayIcon"/>
    <signal name="NewToolTip"/>
    <signal name="NewStatus">
      <arg name="status" type="s"/>
    </signal>
  </interface>
</node>
)XML";

const char* kDbusMenuIntrospectionXml = R"XML(
<node>
  <interface name="com.canonical.dbusmenu">
    <property name="Version" type="u" access="read"/>
    <property name="TextDirection" type="s" access="read"/>
    <property name="Status" type="s" access="read"/>
    <property name="IconThemePath" type="as" access="read"/>
    <method name="GetLayout">
      <arg name="parentId" type="i" direction="in"/>
      <arg name="recursionDepth" type="i" direction="in"/>
      <arg name="propertyNames" type="as" direction="in"/>
      <arg name="revision" type="u" direction="out"/>
      <arg name="layout" type="(ia{sv}av)" direction="out"/>
    </method>
    <method name="GetGroupProperties">
      <arg name="ids" type="ai" direction="in"/>
      <arg name="propertyNames" type="as" direction="in"/>
      <arg name="properties" type="a(ia{sv})" direction="out"/>
    </method>
    <method name="GetProperty">
      <arg name="id" type="i" direction="in"/>
      <arg name="name" type="s" direction="in"/>
      <arg name="value" type="v" direction="out"/>
    </method>
    <method name="Event">
      <arg name="id" type="i" direction="in"/>
      <arg name="eventId" type="s" direction="in"/>
      <arg name="data" type="v" direction="in"/>
      <arg name="timestamp" type="u" direction="in"/>
    </method>
    <method name="EventGroup">
      <arg name="events" type="a(isvu)" direction="in"/>
      <arg name="idErrors" type="ai" direction="out"/>
    </method>
    <method name="AboutToShow">
      <arg name="id" type="i" direction="in"/>
      <arg name="needUpdate" type="b" direction="out"/>
    </method>
    <method name="AboutToShowGroup">
      <arg name="ids" type="ai" direction="in"/>
      <arg name="updatesNeeded" type="ai" direction="out"/>
      <arg name="idErrors" type="ai" direction="out"/>
    </method>
    <signal name="ItemsPropertiesUpdated">
      <arg name="updatedProps" type="a(ia{sv})"/>
      <arg name="removedProps" type="a(ias)"/>
    </signal>
    <signal name="LayoutUpdated">
      <arg name="revision" type="u"/>
      <arg name="parent" type="i"/>
    </signal>
  </interface>
</node>
)XML";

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

// Encodes a procedural Vitter icon into SNI IconPixmap format: a(iiay),
// where each pixel is ARGB32 in network byte order (A, R, G, B).
GVariant* BuildSniIconPixmapVariant(uint32_t bg_argb, uint32_t fg_argb) {
  GVariantBuilder array_builder;
  g_variant_builder_init(&array_builder, G_VARIANT_TYPE("a(iiay)"));
  const int sizes[] = {32, 64};
  for (int sz : sizes) {
    g_autoptr(GdkPixbuf) pb = CreateVitterIconPixbuf(sz, bg_argb, fg_argb);
    if (!pb) continue;
    const guchar* src = gdk_pixbuf_get_pixels(pb);
    const int rowstride = gdk_pixbuf_get_rowstride(pb);
    const int n_ch = gdk_pixbuf_get_n_channels(pb);
    std::vector<uint8_t> argb(static_cast<size_t>(sz) * sz * 4);
    for (int y = 0; y < sz; ++y) {
      const guchar* row = src + y * rowstride;
      for (int x = 0; x < sz; ++x) {
        const guchar* px = row + x * n_ch;
        const size_t idx = (static_cast<size_t>(y) * sz + x) * 4;
        argb[idx + 0] = px[3];  // A
        argb[idx + 1] = px[0];  // R
        argb[idx + 2] = px[1];  // G
        argb[idx + 3] = px[2];  // B
      }
    }
    GVariant* bytes = g_variant_new_fixed_array(
        G_VARIANT_TYPE_BYTE, argb.data(), argb.size(), sizeof(uint8_t));
    g_variant_builder_add(&array_builder, "(ii@ay)", sz, sz, bytes);
  }
  return g_variant_builder_end(&array_builder);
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

bool ShouldUseGtkHeaderBar(GtkWindow* window) {
  const gchar* desktop_env = g_getenv("XDG_CURRENT_DESKTOP");
  if (desktop_env && desktop_env[0] != '\0') {
    std::string lower(desktop_env);
    std::transform(lower.begin(), lower.end(), lower.begin(),
                   [](unsigned char c) { return std::tolower(c); });
    // Use native KWin/SSD decorations on KDE Plasma, XFCE, LXQt, Sway, Hyprland, etc.
    if (lower.find("kde") != std::string::npos ||
        lower.find("plasma") != std::string::npos ||
        lower.find("xfce") != std::string::npos ||
        lower.find("lxqt") != std::string::npos ||
        lower.find("sway") != std::string::npos ||
        lower.find("hyprland") != std::string::npos) {
      return false;
    }
    const bool is_gnome_like = lower.find("gnome") != std::string::npos ||
                               lower.find("pantheon") != std::string::npos ||
                               lower.find("budgie") != std::string::npos;
    if (!is_gnome_like) {
      return false;
    }
  }
#ifdef GDK_WINDOWING_X11
  GdkScreen* screen = gtk_window_get_screen(window);
  if (GDK_IS_X11_SCREEN(screen)) {
    const gchar* wm_name = gdk_x11_screen_get_window_manager_name(screen);
    if (g_strcmp0(wm_name, "GNOME Shell") != 0) {
      return false;
    }
  }
#endif
  return true;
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

bool ReadBoolArg(FlValue* map, const char* key, bool fallback) {
  FlValue* val = fl_value_lookup_string(map, key);
  if (!val || fl_value_get_type(val) != FL_VALUE_TYPE_BOOL) return fallback;
  return fl_value_get_bool(val);
}

GVariant* BuildMenuItemProps(int32_t id) {
  GVariantBuilder b;
  g_variant_builder_init(&b, G_VARIANT_TYPE("a{sv}"));
  if (id == 0) {
    g_variant_builder_add(&b, "{sv}", "children-display",
                          g_variant_new_string("submenu"));
  } else if (id == 1) {
    g_variant_builder_add(&b, "{sv}", "label",
                          g_variant_new_string("Open Vitter"));
    g_variant_builder_add(&b, "{sv}", "enabled", g_variant_new_boolean(TRUE));
    g_variant_builder_add(&b, "{sv}", "visible", g_variant_new_boolean(TRUE));
  } else if (id == 2) {
    g_variant_builder_add(&b, "{sv}", "type",
                          g_variant_new_string("separator"));
    g_variant_builder_add(&b, "{sv}", "visible", g_variant_new_boolean(TRUE));
  } else if (id == 3) {
    g_variant_builder_add(&b, "{sv}", "label", g_variant_new_string("Quit"));
    g_variant_builder_add(&b, "{sv}", "enabled", g_variant_new_boolean(TRUE));
    g_variant_builder_add(&b, "{sv}", "visible", g_variant_new_boolean(TRUE));
  }
  return g_variant_builder_end(&b);
}

GVariant* BuildMenuItemNode(int32_t id) {
  GVariantBuilder children;
  g_variant_builder_init(&children, G_VARIANT_TYPE("av"));
  return g_variant_new("(i@a{sv}@av)", id, BuildMenuItemProps(id),
                       g_variant_builder_end(&children));
}

GVariant* BuildMenuLayout(int32_t parent_id) {
  GVariantBuilder children;
  g_variant_builder_init(&children, G_VARIANT_TYPE("av"));
  if (parent_id == 0) {
    g_variant_builder_add(&children, "v", BuildMenuItemNode(1));
    g_variant_builder_add(&children, "v", BuildMenuItemNode(2));
    g_variant_builder_add(&children, "v", BuildMenuItemNode(3));
  }
  return g_variant_new("(i@a{sv}@av)", parent_id, BuildMenuItemProps(parent_id),
                       g_variant_builder_end(&children));
}

}  // namespace

struct _MyApplication {
  GtkApplication parent_instance;
  char** dart_entrypoint_arguments;
  GtkWindow* window;
  FlMethodChannel* desktop_channel;
  gboolean minimize_to_tray;
  gboolean force_quit;
  uint32_t icon_bg_argb;
  uint32_t icon_fg_argb;
  // KDE Plasma / FreeDesktop StatusNotifierItem (SNI) + DBusMenu over GDBus
  GDBusConnection* session_bus;
  GDBusNodeInfo* sni_node_info;
  GDBusNodeInfo* menu_node_info;
  guint sni_reg_id;
  guint menu_reg_id;
  guint sni_watcher_id;
  guint notif_signal_id;
  guint32 last_notif_id;
  gboolean sni_registered;
  // Legacy X11 fallback tray icon (used only when SNI watcher is absent)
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

static void toggle_main_window(MyApplication* self) {
  if (!self->window) return;
  if (gtk_widget_get_visible(GTK_WIDGET(self->window)) &&
      gtk_window_is_active(self->window)) {
    gtk_widget_hide(GTK_WIDGET(self->window));
  } else {
    show_main_window(self);
  }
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

static gboolean has_active_tray(MyApplication* self) {
  if (self->sni_registered) return TRUE;
  G_GNUC_BEGIN_IGNORE_DEPRECATIONS
  if (self->status_icon && gtk_status_icon_is_embedded(self->status_icon)) {
    return TRUE;
  }
  G_GNUC_END_IGNORE_DEPRECATIONS
  return FALSE;
}

static void apply_custom_app_icon(MyApplication* self, uint32_t bg_argb,
                                  uint32_t fg_argb) {
  self->icon_bg_argb = bg_argb;
  self->icon_fg_argb = fg_argb;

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

  if (self->session_bus && self->sni_reg_id != 0) {
    g_dbus_connection_emit_signal(self->session_bus, nullptr, kSniObjectPath,
                                  kSniIface, "NewIcon", nullptr, nullptr);
  }
}

// --- KDE / FreeDesktop StatusNotifierItem D-Bus callbacks ---

static void sni_method_call(GDBusConnection* /*conn*/,
                            const gchar* /*sender*/,
                            const gchar* /*object_path*/,
                            const gchar* /*interface_name*/,
                            const gchar* method_name,
                            GVariant* /*parameters*/,
                            GDBusMethodInvocation* invocation,
                            gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  if (g_strcmp0(method_name, "Activate") == 0) {
    toggle_main_window(self);
  } else if (g_strcmp0(method_name, "SecondaryActivate") == 0) {
    show_main_window(self);
  }
  g_dbus_method_invocation_return_value(invocation, nullptr);
}

static GVariant* sni_get_property(GDBusConnection* /*conn*/,
                                  const gchar* /*sender*/,
                                  const gchar* /*object_path*/,
                                  const gchar* /*interface_name*/,
                                  const gchar* property_name,
                                  GError** /*error*/, gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  if (g_strcmp0(property_name, "Category") == 0) {
    return g_variant_new_string("Communications");
  }
  if (g_strcmp0(property_name, "Id") == 0) {
    return g_variant_new_string("vitter");
  }
  if (g_strcmp0(property_name, "Title") == 0) {
    return g_variant_new_string("Vitter");
  }
  if (g_strcmp0(property_name, "Status") == 0) {
    return g_variant_new_string("Active");
  }
  if (g_strcmp0(property_name, "WindowId") == 0) {
    return g_variant_new_int32(0);
  }
  if (g_strcmp0(property_name, "IconName") == 0 ||
      g_strcmp0(property_name, "OverlayIconName") == 0 ||
      g_strcmp0(property_name, "AttentionIconName") == 0 ||
      g_strcmp0(property_name, "AttentionMovieName") == 0) {
    return g_variant_new_string("");
  }
  if (g_strcmp0(property_name, "IconPixmap") == 0) {
    return BuildSniIconPixmapVariant(self->icon_bg_argb, self->icon_fg_argb);
  }
  if (g_strcmp0(property_name, "OverlayIconPixmap") == 0 ||
      g_strcmp0(property_name, "AttentionIconPixmap") == 0) {
    GVariantBuilder empty;
    g_variant_builder_init(&empty, G_VARIANT_TYPE("a(iiay)"));
    return g_variant_builder_end(&empty);
  }
  if (g_strcmp0(property_name, "ToolTip") == 0) {
    GVariantBuilder empty_pix;
    g_variant_builder_init(&empty_pix, G_VARIANT_TYPE("a(iiay)"));
    return g_variant_new("(s@a(iiay)ss)", "", g_variant_builder_end(&empty_pix),
                         "Vitter", "");
  }
  if (g_strcmp0(property_name, "ItemIsMenu") == 0) {
    return g_variant_new_boolean(FALSE);
  }
  if (g_strcmp0(property_name, "Menu") == 0) {
    return g_variant_new_object_path(kMenuObjectPath);
  }
  return nullptr;
}

static const GDBusInterfaceVTable kSniVTable = {
    sni_method_call,
    sni_get_property,
    nullptr,
    {nullptr},
};

// --- com.canonical.dbusmenu D-Bus callbacks (native KDE Plasma tray menu) ---

static void menu_method_call(GDBusConnection* /*conn*/,
                             const gchar* /*sender*/,
                             const gchar* /*object_path*/,
                             const gchar* /*interface_name*/,
                             const gchar* method_name, GVariant* parameters,
                             GDBusMethodInvocation* invocation,
                             gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  if (g_strcmp0(method_name, "GetLayout") == 0) {
    gint32 parent_id = 0;
    g_variant_get(parameters, "(ii@as)", &parent_id, nullptr, nullptr);
    GVariant* layout = BuildMenuLayout(parent_id);
    g_dbus_method_invocation_return_value(
        invocation, g_variant_new("(u@(ia{sv}av))", 1u, layout));
    return;
  }
  if (g_strcmp0(method_name, "GetGroupProperties") == 0) {
    GVariant* ids_var = nullptr;
    g_variant_get(parameters, "(@ai@as)", &ids_var, nullptr);
    GVariantBuilder res;
    g_variant_builder_init(&res, G_VARIANT_TYPE("a(ia{sv})"));
    if (ids_var) {
      GVariantIter iter;
      gint32 id = 0;
      g_variant_iter_init(&iter, ids_var);
      while (g_variant_iter_next(&iter, "i", &id)) {
        g_variant_builder_add(&res, "(i@a{sv})", id, BuildMenuItemProps(id));
      }
      g_variant_unref(ids_var);
    }
    g_dbus_method_invocation_return_value(
        invocation, g_variant_new("(@a(ia{sv}))", g_variant_builder_end(&res)));
    return;
  }
  if (g_strcmp0(method_name, "GetProperty") == 0) {
    gint32 id = 0;
    const gchar* name = nullptr;
    g_variant_get(parameters, "(i&s)", &id, &name);
    g_autoptr(GVariant) props = BuildMenuItemProps(id);
    g_autoptr(GVariant) found = g_variant_lookup_value(props, name, nullptr);
    if (!found) {
      found = g_variant_ref_sink(g_variant_new_string(""));
    }
    g_dbus_method_invocation_return_value(invocation,
                                          g_variant_new("(v)", found));
    return;
  }
  if (g_strcmp0(method_name, "Event") == 0) {
    gint32 id = 0;
    const gchar* event_id = nullptr;
    g_variant_get(parameters, "(i&svu)", &id, &event_id, nullptr, nullptr);
    if (g_strcmp0(event_id, "clicked") == 0) {
      if (id == 1) {
        show_main_window(self);
      } else if (id == 3) {
        quit_application(self);
      }
    }
    g_dbus_method_invocation_return_value(invocation, nullptr);
    return;
  }
  if (g_strcmp0(method_name, "EventGroup") == 0) {
    GVariantIter* iter = nullptr;
    g_variant_get(parameters, "(a(isvu))", &iter);
    if (iter) {
      gint32 id = 0;
      const gchar* event_id = nullptr;
      while (g_variant_iter_loop(iter, "(i&svu)", &id, &event_id, nullptr,
                                 nullptr)) {
        if (g_strcmp0(event_id, "clicked") == 0) {
          if (id == 1) {
            show_main_window(self);
          } else if (id == 3) {
            quit_application(self);
          }
        }
      }
      g_variant_iter_free(iter);
    }
    GVariantBuilder errs;
    g_variant_builder_init(&errs, G_VARIANT_TYPE("ai"));
    g_dbus_method_invocation_return_value(
        invocation, g_variant_new("(@ai)", g_variant_builder_end(&errs)));
    return;
  }
  if (g_strcmp0(method_name, "AboutToShow") == 0) {
    g_dbus_method_invocation_return_value(invocation,
                                          g_variant_new("(b)", FALSE));
    return;
  }
  if (g_strcmp0(method_name, "AboutToShowGroup") == 0) {
    GVariantBuilder a, b;
    g_variant_builder_init(&a, G_VARIANT_TYPE("ai"));
    g_variant_builder_init(&b, G_VARIANT_TYPE("ai"));
    g_dbus_method_invocation_return_value(
        invocation, g_variant_new("(@ai@ai)", g_variant_builder_end(&a),
                                  g_variant_builder_end(&b)));
    return;
  }
  g_dbus_method_invocation_return_value(invocation, nullptr);
}

static GVariant* menu_get_property(GDBusConnection* /*conn*/,
                                   const gchar* /*sender*/,
                                   const gchar* /*object_path*/,
                                   const gchar* /*interface_name*/,
                                   const gchar* property_name,
                                   GError** /*error*/, gpointer /*user_data*/) {
  if (g_strcmp0(property_name, "Version") == 0) {
    return g_variant_new_uint32(3);
  }
  if (g_strcmp0(property_name, "TextDirection") == 0) {
    return g_variant_new_string("ltr");
  }
  if (g_strcmp0(property_name, "Status") == 0) {
    return g_variant_new_string("normal");
  }
  if (g_strcmp0(property_name, "IconThemePath") == 0) {
    GVariantBuilder empty;
    g_variant_builder_init(&empty, G_VARIANT_TYPE("as"));
    return g_variant_builder_end(&empty);
  }
  return nullptr;
}

static const GDBusInterfaceVTable kMenuVTable = {
    menu_method_call,
    menu_get_property,
    nullptr,
    {nullptr},
};

static void on_sni_register_done(GObject* source, GAsyncResult* res,
                                 gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  g_autoptr(GError) error = nullptr;
  g_autoptr(GVariant) reply =
      g_dbus_connection_call_finish(G_DBUS_CONNECTION(source), res, &error);
  if (reply != nullptr && error == nullptr) {
    self->sni_registered = TRUE;
    // Hide legacy X11 GtkStatusIcon so KDE Plasma does not show duplicate icons
    G_GNUC_BEGIN_IGNORE_DEPRECATIONS
    if (self->status_icon) {
      gtk_status_icon_set_visible(self->status_icon, FALSE);
    }
    G_GNUC_END_IGNORE_DEPRECATIONS
  }
}

static void on_sni_watcher_appeared(GDBusConnection* conn,
                                    const gchar* /*name*/,
                                    const gchar* /*name_owner*/,
                                    gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  if (!conn || self->sni_reg_id == 0) return;
  const gchar* unique_name = g_dbus_connection_get_unique_name(conn);
  if (!unique_name) return;
  g_dbus_connection_call(
      conn, kSniWatcherBus, kSniWatcherPath, kSniWatcherIface,
      "RegisterStatusNotifierItem", g_variant_new("(s)", unique_name), nullptr,
      G_DBUS_CALL_FLAGS_NONE, 3000, nullptr, on_sni_register_done, self);
}

static void on_sni_watcher_vanished(GDBusConnection* /*conn*/,
                                    const gchar* /*name*/, gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  self->sni_registered = FALSE;
  // Fall back to GtkStatusIcon on bare X11 WMs without a StatusNotifierWatcher
  G_GNUC_BEGIN_IGNORE_DEPRECATIONS
  if (self->status_icon && !self->force_quit) {
    gtk_status_icon_set_visible(self->status_icon, TRUE);
  }
  G_GNUC_END_IGNORE_DEPRECATIONS
}

static void on_fdo_notification_action(GDBusConnection* /*conn*/,
                                       const gchar* /*sender_name*/,
                                       const gchar* /*object_path*/,
                                       const gchar* /*interface_name*/,
                                       const gchar* /*signal_name*/,
                                       GVariant* parameters,
                                       gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  guint32 id = 0;
  const gchar* action_key = nullptr;
  g_variant_get(parameters, "(u&s)", &id, &action_key);
  if (id != 0 && id == self->last_notif_id &&
      g_strcmp0(action_key, "default") == 0) {
    show_main_window(self);
  }
}

static void setup_dbus_desktop_integration(MyApplication* self) {
  g_autoptr(GError) error = nullptr;
  self->session_bus = g_bus_get_sync(G_BUS_TYPE_SESSION, nullptr, &error);
  if (!self->session_bus) {
    return;
  }

  self->sni_node_info =
      g_dbus_node_info_new_for_xml(kSniIntrospectionXml, nullptr);
  self->menu_node_info =
      g_dbus_node_info_new_for_xml(kDbusMenuIntrospectionXml, nullptr);

  if (self->sni_node_info && self->sni_node_info->interfaces &&
      self->sni_node_info->interfaces[0]) {
    self->sni_reg_id = g_dbus_connection_register_object(
        self->session_bus, kSniObjectPath, self->sni_node_info->interfaces[0],
        &kSniVTable, self, nullptr, nullptr);
  }
  if (self->menu_node_info && self->menu_node_info->interfaces &&
      self->menu_node_info->interfaces[0]) {
    self->menu_reg_id = g_dbus_connection_register_object(
        self->session_bus, kMenuObjectPath, self->menu_node_info->interfaces[0],
        &kMenuVTable, self, nullptr, nullptr);
  }

  // Watch KDE/FreeDesktop StatusNotifierWatcher (auto-re-registers if plasmashell restarts)
  self->sni_watcher_id = g_bus_watch_name_on_connection(
      self->session_bus, kSniWatcherBus, G_BUS_NAME_WATCHER_FLAGS_NONE,
      on_sni_watcher_appeared, on_sni_watcher_vanished, self, nullptr);

  // Focus Vitter window when user clicks a KDE/FDO notification
  self->notif_signal_id = g_dbus_connection_signal_subscribe(
      self->session_bus, kFdoNotifBus, kFdoNotifIface, "ActionInvoked",
      kFdoNotifPath, nullptr, G_DBUS_SIGNAL_FLAGS_NONE,
      on_fdo_notification_action, self, nullptr);
}

static gboolean send_fdo_notification(MyApplication* self,
                                      const std::string& title,
                                      const std::string& body,
                                      const std::string& avatar_path,
                                      bool play_sound) {
  if (!self->session_bus || body.empty()) return FALSE;

  GVariantBuilder actions;
  g_variant_builder_init(&actions, G_VARIANT_TYPE("as"));
  g_variant_builder_add(&actions, "s", "default");
  g_variant_builder_add(&actions, "s", "Open Vitter");

  GVariantBuilder hints;
  g_variant_builder_init(&hints, G_VARIANT_TYPE("a{sv}"));
  g_variant_builder_add(&hints, "{sv}", "desktop-entry",
                        g_variant_new_string("vitter"));
  g_variant_builder_add(&hints, "{sv}", "category",
                        g_variant_new_string("im.received"));
  if (!play_sound) {
    g_variant_builder_add(&hints, "{sv}", "suppress-sound",
                          g_variant_new_boolean(TRUE));
  }

  g_autoptr(GdkPixbuf) avatar = LoadCircularAvatarPixbuf(avatar_path, 96);
  if (avatar) {
    const int w = gdk_pixbuf_get_width(avatar);
    const int h = gdk_pixbuf_get_height(avatar);
    const int rowstride = gdk_pixbuf_get_rowstride(avatar);
    const int channels = gdk_pixbuf_get_n_channels(avatar);
    const gboolean has_alpha = gdk_pixbuf_get_has_alpha(avatar);
    const int bps = gdk_pixbuf_get_bits_per_sample(avatar);
    const gsize byte_len = gdk_pixbuf_get_byte_length(avatar);
    const guchar* pixels = gdk_pixbuf_get_pixels(avatar);
    GVariant* pixel_bytes = g_variant_new_fixed_array(
        G_VARIANT_TYPE_BYTE, pixels, byte_len, sizeof(guchar));
    GVariant* image_data = g_variant_new("(iiibii@ay)", w, h, rowstride,
                                         has_alpha, bps, channels, pixel_bytes);
    g_variant_builder_add(&hints, "{sv}", "image-data", image_data);
  }

  g_autoptr(GError) error = nullptr;
  g_autoptr(GVariant) reply = g_dbus_connection_call_sync(
      self->session_bus, kFdoNotifBus, kFdoNotifPath, kFdoNotifIface, "Notify",
      g_variant_new("(susss@as@a{sv}i)", "Vitter", 0u, avatar ? "" : "vitter",
                    title.c_str(), body.c_str(),
                    g_variant_builder_end(&actions),
                    g_variant_builder_end(&hints), -1),
      G_VARIANT_TYPE("(u)"), G_DBUS_CALL_FLAGS_NONE, 2000, nullptr, &error);
  if (reply && !error) {
    g_variant_get(reply, "(u)", &self->last_notif_id);
    return TRUE;
  }
  return FALSE;
}

static gboolean on_window_delete_event(GtkWidget* widget, GdkEvent* /*event*/,
                                       gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  if (self->minimize_to_tray && !self->force_quit && has_active_tray(self)) {
    gtk_widget_hide(widget);
    return TRUE;
  }
  return FALSE;
}

static void on_tray_activate(gpointer /*status_icon*/, gpointer user_data) {
  toggle_main_window(MY_APPLICATION(user_data));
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
      const bool play_sound = ReadBoolArg(args, "sound", true);
      if (send_fdo_notification(self, title, body, avatar_path, play_sound)) {
        response = FL_METHOD_RESPONSE(fl_method_success_response_new(nullptr));
      } else {
        response = FL_METHOD_RESPONSE(fl_method_error_response_new(
            "UNAVAILABLE", "org.freedesktop.Notifications unavailable",
            nullptr));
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
static void first_frame_cb(MyApplication* /*self*/, FlView* view) {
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

  if (ShouldUseGtkHeaderBar(window)) {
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

  // Set up legacy X11 GtkStatusIcon (hidden automatically once KDE/SNI registers)
  G_GNUC_BEGIN_IGNORE_DEPRECATIONS
  self->status_icon = gtk_status_icon_new();
  gtk_status_icon_set_tooltip_text(self->status_icon, "Vitter");
  gtk_status_icon_set_visible(self->status_icon, FALSE);
  g_signal_connect(self->status_icon, "activate", G_CALLBACK(on_tray_activate),
                   self);
  g_signal_connect(self->status_icon, "popup-menu",
                   G_CALLBACK(on_tray_popup_menu), self);
  G_GNUC_END_IGNORE_DEPRECATIONS

  apply_custom_app_icon(self, 0xFF7360F2, 0xFFFFFFFF);
  setup_dbus_desktop_integration(self);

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

static void my_application_startup(GApplication* application) {
  G_APPLICATION_CLASS(my_application_parent_class)->startup(application);
}

static void my_application_shutdown(GApplication* application) {
  G_APPLICATION_CLASS(my_application_parent_class)->shutdown(application);
}

static void my_application_dispose(GObject* object) {
  MyApplication* self = MY_APPLICATION(object);
  if (self->sni_watcher_id != 0) {
    g_bus_unwatch_name(self->sni_watcher_id);
    self->sni_watcher_id = 0;
  }
  if (self->session_bus) {
    if (self->notif_signal_id != 0) {
      g_dbus_connection_signal_unsubscribe(self->session_bus,
                                           self->notif_signal_id);
      self->notif_signal_id = 0;
    }
    if (self->sni_reg_id != 0) {
      g_dbus_connection_unregister_object(self->session_bus, self->sni_reg_id);
      self->sni_reg_id = 0;
    }
    if (self->menu_reg_id != 0) {
      g_dbus_connection_unregister_object(self->session_bus, self->menu_reg_id);
      self->menu_reg_id = 0;
    }
    g_clear_object(&self->session_bus);
  }
  g_clear_pointer(&self->sni_node_info, g_dbus_node_info_unref);
  g_clear_pointer(&self->menu_node_info, g_dbus_node_info_unref);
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
  self->icon_bg_argb = 0xFF7360F2;
  self->icon_fg_argb = 0xFFFFFFFF;
  self->session_bus = nullptr;
  self->sni_node_info = nullptr;
  self->menu_node_info = nullptr;
  self->sni_reg_id = 0;
  self->menu_reg_id = 0;
  self->sni_watcher_id = 0;
  self->notif_signal_id = 0;
  self->last_notif_id = 0;
  self->sni_registered = FALSE;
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

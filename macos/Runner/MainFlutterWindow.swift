import Cocoa
import FlutterMacOS
import UserNotifications

final class DesktopShellBridge: NSObject, NSWindowDelegate {
  static let shared = DesktopShellBridge()

  weak var window: NSWindow?
  private var channel: FlutterMethodChannel?
  private var statusItem: NSStatusItem?
  var minimizeToTray: Bool = false
  var forceQuit: Bool = false

  func attach(to window: NSWindow, controller: FlutterViewController) {
    self.window = window
    window.delegate = self
    window.title = "Vitter"

    setupStatusItem()
    applyAppIconColor(bgArgb: 0xFF7360F2, fgArgb: 0xFFFFFFFF)

    let methodChannel = FlutterMethodChannel(
      name: "vitter/desktop",
      binaryMessenger: controller.engine.binaryMessenger
    )
    methodChannel.setMethodCallHandler { [weak self] call, result in
      self?.handle(call: call, result: result)
    }
    self.channel = methodChannel
  }

  func notifyFilesDropped(_ paths: [String]) {
    guard !paths.isEmpty else { return }
    channel?.invokeMethod("filesDropped", arguments: paths)
  }

  func showMainWindow() {
    guard let window = self.window else { return }
    NSApp.activate(ignoringOtherApps: true)
    window.makeKeyAndOrderFront(nil)
  }

  @objc private func openWindowAction(_ sender: Any?) {
    showMainWindow()
  }

  @objc private func quitAppAction(_ sender: Any?) {
    quitNow()
  }

  func quitNow() {
    forceQuit = true
    if let item = statusItem {
      NSStatusBar.system.removeStatusItem(item)
      statusItem = nil
    }
    NSApp.terminate(nil)
  }

  func windowShouldClose(_ sender: NSWindow) -> Bool {
    if minimizeToTray && !forceQuit {
      sender.orderOut(nil)
      return false
    }
    return true
  }

  private func setupStatusItem() {
    guard statusItem == nil else { return }
    let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    item.button?.toolTip = "Vitter"

    let menu = NSMenu()
    let openItem = NSMenuItem(
      title: "Open Vitter",
      action: #selector(openWindowAction(_:)),
      keyEquivalent: ""
    )
    openItem.target = self
    menu.addItem(openItem)
    menu.addItem(NSMenuItem.separator())
    let quitItem = NSMenuItem(
      title: "Quit",
      action: #selector(quitAppAction(_:)),
      keyEquivalent: "q"
    )
    quitItem.target = self
    menu.addItem(quitItem)
    item.menu = menu
    statusItem = item
  }

  private func handle(call: FlutterMethodCall, result: @escaping FlutterResult) {
    switch call.method {
    case "setMinimizeToTray":
      if let enabled = call.arguments as? Bool {
        minimizeToTray = enabled
      }
      result(nil)

    case "setAppIconColor":
      if let map = call.arguments as? [String: Any] {
        let bg = (map["bg"] as? NSNumber)?.uint32Value ?? 0xFF7360F2
        let fg = (map["fg"] as? NSNumber)?.uint32Value ?? 0xFFFFFFFF
        applyAppIconColor(bgArgb: bg, fgArgb: fg)
      }
      result(nil)

    case "showNotification":
      guard let map = call.arguments as? [String: Any] else {
        result(nil)
        return
      }
      let title = (map["title"] as? String) ?? "Vitter"
      let body = (map["body"] as? String) ?? ""
      let avatarPath = (map["avatarPath"] as? String) ?? ""
      let playSound = (map["sound"] as? Bool) ?? true
      showNativeNotification(
        title: title,
        body: body,
        avatarPath: avatarPath,
        playSound: playSound,
        result: result
      )

    case "quitApp":
      result(nil)
      quitNow()

    default:
      result(FlutterMethodNotImplemented)
    }
  }

  private func colorFromArgb(_ argb: UInt32) -> NSColor {
    let a = CGFloat((argb >> 24) & 0xFF) / 255.0
    let r = CGFloat((argb >> 16) & 0xFF) / 255.0
    let g = CGFloat((argb >> 8) & 0xFF) / 255.0
    let b = CGFloat(argb & 0xFF) / 255.0
    return NSColor(srgbRed: r, green: g, blue: b, alpha: a)
  }

  private func renderVitterIcon(size: CGFloat, bgArgb: UInt32, fgArgb: UInt32) -> NSImage {
    let image = NSImage(size: NSSize(width: size, height: size))
    image.lockFocus()
    defer { image.unlockFocus() }

    let pad = size * 0.06
    let rect = NSRect(x: pad, y: pad, width: size - pad * 2, height: size - pad * 2)
    let radius = size * 0.24
    let bgPath = NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius)
    colorFromArgb(bgArgb).setFill()
    bgPath.fill()

    // CoreGraphics / AppKit Y-axis points upward (y=0 at bottom)
    let vPath = NSBezierPath()
    vPath.lineCapStyle = .round
    vPath.lineJoinStyle = .round
    vPath.lineWidth = size * 0.176
    vPath.move(to: NSPoint(x: size * 0.28, y: size * 0.70))
    vPath.line(to: NSPoint(x: size * 0.50, y: size * 0.28))
    vPath.line(to: NSPoint(x: size * 0.72, y: size * 0.70))
    colorFromArgb(fgArgb).setStroke()
    vPath.stroke()

    return image
  }

  private func applyAppIconColor(bgArgb: UInt32, fgArgb: UInt32) {
    NSApp.applicationIconImage = renderVitterIcon(size: 256, bgArgb: bgArgb, fgArgb: fgArgb)
    if let button = statusItem?.button {
      let trayImg = renderVitterIcon(size: 18, bgArgb: bgArgb, fgArgb: fgArgb)
      trayImg.isTemplate = false
      button.image = trayImg
    }
  }

  private func showNativeNotification(
    title: String,
    body: String,
    avatarPath: String,
    playSound: Bool,
    result: @escaping FlutterResult
  ) {
    guard !body.isEmpty, Bundle.main.bundleIdentifier != nil else {
      result(FlutterError(code: "UNAVAILABLE", message: "Bundle ID unavailable", details: nil))
      return
    }
    let center = UNUserNotificationCenter.current()
    center.requestAuthorization(options: [.alert, .sound]) { granted, error in
      if !granted || error != nil {
        DispatchQueue.main.async {
          result(FlutterError(code: "DENIED", message: "Notification permission denied", details: nil))
        }
        return
      }
      let content = UNMutableNotificationContent()
      content.title = title
      content.body = body
      if playSound {
        content.sound = .default
      }
      if !avatarPath.isEmpty && FileManager.default.fileExists(atPath: avatarPath) {
        let srcUrl = URL(fileURLWithPath: avatarPath)
        let ext = srcUrl.pathExtension.isEmpty ? "jpg" : srcUrl.pathExtension
        let tmpUrl = FileManager.default.temporaryDirectory
          .appendingPathComponent("vitter_notif_\(UUID().uuidString).\(ext)")
        if (try? FileManager.default.copyItem(at: srcUrl, to: tmpUrl)) != nil,
           let attachment = try? UNNotificationAttachment(identifier: "avatar", url: tmpUrl, options: nil) {
          content.attachments = [attachment]
        }
      }
      let request = UNNotificationRequest(
        identifier: "vitter-\(UUID().uuidString)",
        content: content,
        trigger: nil
      )
      center.add(request) { addError in
        DispatchQueue.main.async {
          if let addError = addError {
            result(FlutterError(code: "FAILED", message: addError.localizedDescription, details: nil))
          } else {
            result(nil)
          }
        }
      }
    }
  }
}

class MainFlutterWindow: NSWindow, NSDraggingDestination {
  override func awakeFromNib() {
    let flutterViewController = FlutterViewController()
    let windowFrame = self.frame
    self.contentViewController = flutterViewController
    self.setFrame(windowFrame, display: true)

    RegisterGeneratedPlugins(registry: flutterViewController)
    DesktopShellBridge.shared.attach(to: self, controller: flutterViewController)
    self.registerForDraggedTypes([.fileURL])

    super.awakeFromNib()
  }

  func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation {
    let pb = sender.draggingPasteboard
    if pb.canReadObject(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) {
      return .copy
    }
    return []
  }

  func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
    let pb = sender.draggingPasteboard
    guard let urls = pb.readObjects(
      forClasses: [NSURL.self],
      options: [.urlReadingFileURLsOnly: true]
    ) as? [URL] else {
      return false
    }
    let paths = urls.filter { $0.isFileURL }.map { $0.path }
    if paths.isEmpty {
      return false
    }
    DesktopShellBridge.shared.notifyFilesDropped(paths)
    return true
  }
}

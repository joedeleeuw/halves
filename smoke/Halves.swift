import AppKit

struct Failure: Error, CustomStringConvertible {
  let description: String
  init(_ message: String) { description = message }
}

let app = NSApplication.shared
let prior = NSWorkspace.shared.frontmostApplication
let own = ProcessInfo.processInfo.processIdentifier
let windows = (0..<3).map { index -> NSWindow in
  let window = NSWindow(
    contentRect: NSRect(x: 0, y: 0, width: 400, height: 240),
    styleMask: [.titled, .resizable, .closable, .miniaturizable], backing: .buffered, defer: false)
  window.title = "Halves • \(index+1)"
  window.isReleasedWhenClosed = false
  window.center()
  return window
}
let first = windows[0]
let second = windows[1]
let third = windows[2]
let changed = DispatchSemaphore(value: 0)
let events = [
  NSWindow.didResizeNotification, NSWindow.didMoveNotification, NSWindow.didBecomeKeyNotification,
  NSWindow.didMiniaturizeNotification, NSWindow.didDeminiaturizeNotification,
  NSApplication.didChangeScreenParametersNotification,
].map { event in
  NotificationCenter.default.addObserver(forName: event, object: nil, queue: .main) { _ in
    changed.signal()
  }
}
let appPath = CommandLine.arguments[1]
let measuredHoldMs = 1494
let measuredPlacementMs = 451
let limitMs = measuredHoldMs + windows.count * measuredPlacementMs

func waitFor(_ name: String, _ check: () -> Bool) throws {
  let until = DispatchTime.now() + .milliseconds(limitMs)
  while !DispatchQueue.main.sync(execute: check) {
    guard changed.wait(timeout: until) == .success else {
      try DispatchQueue.main.sync {
        if !check() { throw Failure("\(name) failed at \(windows.map(\.frame))") }
      }
      break
    }
  }
  print("pass", name)
}
func near(_ a: NSRect, _ b: NSRect) -> Bool {
  zip([a.minX, a.minY, a.maxX, a.maxY], [b.minX, b.minY, b.maxX, b.maxY]).allSatisfy {
    abs($0.0 - $0.1) <= 1
  }
}
func requireFocus(_ target: NSWindow) throws {
  guard target.isKeyWindow, app.isActive,
    NSWorkspace.shared.frontmostApplication?.processIdentifier == own,
    NSEvent.modifierFlags.intersection([.command, .control, .shift, .option]).isEmpty,
    NSEvent.pressedMouseButtons == 0
  else { throw Failure("Test window lost focus or input is in use") }
}
func edit(_ target: NSWindow, to frame: NSRect) throws {
  try DispatchQueue.main.sync {
    try requireFocus(target)
    target.setFrame(frame, display: true)
    let point = CGPoint(x: frame.midX, y: NSScreen.screens[0].frame.maxY - frame.midY)
    let visible = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as! [[String: Any]]
    let front = visible.first { entry in
      guard entry[kCGWindowLayer as String] as? Int == 0,
        let bounds = entry[kCGWindowBounds as String] as? NSDictionary,
        let rect = CGRect(dictionaryRepresentation: bounds)
      else { return false }
      return rect.contains(point)
    }
    guard front?[kCGWindowNumber as String] as? Int == target.windowNumber
    else { throw Failure("The temporary window is covered") }
    let prior = CGEvent(source: nil)!.location
    for event in [CGEventType.leftMouseDragged, .leftMouseUp] {
      CGEvent(mouseEventSource: nil, mouseType: event, mouseCursorPosition: point, mouseButton: .left)!
        .post(tap: .cgSessionEventTap)
    }
    CGWarpMouseCursorPosition(prior)
  }
}
func send(_ keys: CGKeyCode..., to target: NSWindow) throws {
  try DispatchQueue.main.sync {
    try requireFocus(target)
    for key in keys {
      guard target.isKeyWindow, NSWorkspace.shared.frontmostApplication?.processIdentifier == own
      else { throw Failure("Focus moved") }
      for down in [true, false] {
        let event = CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: down)!
        event.flags = down ? [.maskCommand, .maskNumericPad, .maskSecondaryFn] : []
        event.post(tap: .cghidEventTap)
      }
    }
  }
}
func withHalves(_ mode: Int32, _ check: () throws -> Void) throws {
  let proc = Process()
  let log = Pipe()
  proc.executableURL = URL(fileURLWithPath: appPath)
  proc.arguments = ["-HalvesOnlyPID", String(own), "-HalvesMode", String(mode)]
  proc.standardError = log
  try proc.run()
  defer {
    if proc.isRunning { proc.terminate() }
    proc.waitUntilExit()
    print(String(decoding: log.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self))
  }
  let stream = log.fileHandleForReading
  let ready = String(decoding: stream.availableData, as: UTF8.self)
  print(ready, terminator: "")
  guard ready.contains(["Keyboard", "Snap", "Auto"][Int(mode)]) else {
    throw Failure("Mode failed to start")
  }
  try check()
}
func exercise() throws {
  try waitFor("temporary window owns focus") { first.isKeyWindow && app.isActive }
  var screen: NSRect { first.screen!.visibleFrame }
  var left: NSRect { screen.divided(atDistance: floor(screen.width / 2), from: .minXEdge).slice }
  var right: NSRect {
    screen.divided(atDistance: floor(screen.width / 2), from: .minXEdge).remainder
  }
  var top: NSRect { screen.divided(atDistance: floor(screen.height / 2), from: .maxYEdge).slice }
  var bottom: NSRect {
    screen.divided(atDistance: floor(screen.height / 2), from: .maxYEdge).remainder
  }
  var upper: NSRect { right.divided(atDistance: floor(right.height / 2), from: .maxYEdge).slice }
  var lower: NSRect {
    right.divided(atDistance: floor(right.height / 2), from: .maxYEdge).remainder
  }
  var a: NSRect { top.divided(atDistance: floor(top.width / 2), from: .minXEdge).slice }
  var b: NSRect { top.divided(atDistance: floor(top.width / 2), from: .minXEdge).remainder }
  print("Display", DispatchQueue.main.sync { screen })
  try withHalves(1) {
    for key in [123, 124, 126, 125] {
      try send(CGKeyCode(key), to: first)
      try waitFor("Snap \(key)") {
        near(first.frame, [123: left, 124: right, 126: top, 125: bottom][key]!)
      }
    }
  }
  try withHalves(2) {
    try waitFor("Auto fills available screen") { near(first.frame, screen) }
    try send(123, to: first)
    try waitFor("reserved left half") { near(first.frame, left) }
    DispatchQueue.main.sync { second.makeKeyAndOrderFront(nil) }
    try waitFor("next window fills empty half") {
      near(first.frame, left) && near(second.frame, right)
    }
    DispatchQueue.main.sync { first.makeKeyAndOrderFront(nil) }
    try waitFor("refocus first") { first.isKeyWindow }
    let columns = DispatchQueue.main.sync {
      screen.divided(atDistance: left.width - 80, from: .minXEdge)
    }
    try edit(first, to: columns.slice)
    try waitFor("resizing one column moves the shared edge") {
      near(first.frame, columns.slice) && near(second.frame, columns.remainder)
    }
    let floating = columns.slice.offsetBy(dx: 100, dy: 0)
    try edit(first, to: floating)
    try waitFor("moving a window detaches it") {
      near(first.frame, floating) && near(second.frame, screen)
    }
    try send(123, to: first)
    try waitFor("snapping a floating window rejoins the layout") {
      near(first.frame, left) && near(second.frame, right)
    }
    DispatchQueue.main.sync { third.makeKeyAndOrderFront(nil) }
    try waitFor("third window splits remaining space") {
      near(first.frame, left) && near(second.frame, upper) && near(third.frame, lower)
        && third.isKeyWindow
    }
    try send(125, to: third)
    try waitFor("bottom promotion preserves neighbours") {
      near(first.frame, a) && near(second.frame, b) && near(third.frame, bottom)
    }
    try send(125, 126, to: third)
    try waitFor("repeated snap keeps the same two neighbours") {
      near(third.frame, top)
        && near(
          first.frame, bottom.divided(atDistance: floor(bottom.width / 2), from: .minXEdge).slice)
        && near(
          second.frame,
          bottom.divided(atDistance: floor(bottom.width / 2), from: .minXEdge).remainder)
    }
    DispatchQueue.main.sync { third.close() }
    try waitFor("closing restores columns") { near(first.frame, left) && near(second.frame, right) }
    DispatchQueue.main.sync { second.miniaturize(nil) }
    try waitFor("minimizing reclaims space") {
      second.isMiniaturized && near(first.frame, screen)
    }
    DispatchQueue.main.sync { second.deminiaturize(nil) }
    try waitFor("restoring recovers columns") {
      !second.isMiniaturized && near(first.frame, left) && near(second.frame, right)
    }
    DispatchQueue.main.sync { first.makeKeyAndOrderFront(nil) }
    try waitFor("focus after restoring") { first.isKeyWindow }
    try send(126, to: first)
    try waitFor("stacked windows use the full display width") {
      near(first.frame, top) && near(second.frame, bottom)
    }
    DispatchQueue.main.sync { second.minSize = NSSize(width: right.width + 60, height: 120) }
    try send(123, to: first)
    try waitFor("minimum size moves shared boundary") {
      abs(first.frame.maxX - second.frame.minX) <= 1 && second.frame.width >= right.width + 60
        && abs(second.frame.maxX - screen.maxX) <= 1
    }
  }
  try withHalves(0) {
    let field = DispatchQueue.main.sync { () -> NSTextView in
      let field = NSTextView(frame: first.contentView!.bounds)
      first.contentView!.addSubview(field)
      field.string = "text navigation"
      field.setSelectedRange(NSRange(location: 5, length: 0))
      first.makeFirstResponder(field)
      return field
    }
    let signal = NotificationCenter.default.addObserver(
      forName: NSTextView.didChangeSelectionNotification, object: field, queue: .main
    ) { _ in changed.signal() }
    defer { NotificationCenter.default.removeObserver(signal) }
    try send(123, to: first)
    try waitFor("Keyboard restores text navigation") { field.selectedRange().location == 0 }
  }
}
app.setActivationPolicy(.regular)
app.finishLaunching()
first.makeKeyAndOrderFront(nil)
app.activate(ignoringOtherApps: true)
DispatchQueue.global().async {
  var code: Int32 = 0
  do { try exercise() } catch {
    print(error)
    code = 1
  }
  DispatchQueue.main.sync {
    if NSWorkspace.shared.frontmostApplication?.processIdentifier == own { prior?.activate() }
    for window in windows where window.isVisible { window.close() }
    exit(code)
  }
}
app.run()

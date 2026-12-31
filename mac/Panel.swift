// The menu bar icon and its panel, laid out like the system's own (Wi-Fi, Sound).
import AppKit
import SwiftUI

private struct Title: View {
    let text: String
    var value = ""

    var body: some View {
        HStack {
            Text(text).font(.system(size: 13, weight: .semibold))
            Spacer()
            Text(value).font(.system(size: 12)).monospacedDigit().foregroundStyle(.secondary)
        }
    }
}

/// The round icon of the system's menus: it fills with colour when on.
private struct RoundIcon: View {
    let name: String
    let on: Bool

    var body: some View {
        Image(systemName: name).font(.system(size: 12, weight: .semibold)).foregroundStyle(on ? AnyShapeStyle(.white) : AnyShapeStyle(.primary))
            .frame(width: 26, height: 26)
            .background(on ? AnyShapeStyle(.tint) : AnyShapeStyle(.quaternary), in: .circle)
    }
}

/// A row that lights up under the pointer, like a menu's.
private struct RowStyle: ButtonStyle {
    // Written out: "@State" needs the whole of Xcode since macOS 27's SDK.
    #if DEMO
    private let hover = State(initialValue: true) // to see it in the self-portraits
    #else
    private let hover = State(initialValue: false)
    #endif

    func makeBody(configuration: Configuration) -> some View { Row(hover: hover, pressed: configuration.isPressed, label: configuration.label) }

    private struct Row<L: View>: View {
        let hover: State<Bool>
        let pressed: Bool
        let label: L
        @Environment(\.colorScheme) private var scheme

        /// A plain colour: glass tones down the semantic ones until they can hardly be seen.
        private var light: Color {
            let strength = pressed ? 0.3 : hover.wrappedValue ? 0.18 : 0
            return scheme == .dark ? Color(.sRGB, white: 1, opacity: strength) : Color(.sRGB, white: 0, opacity: strength * 0.8)
        }

        var body: some View {
            label.frame(maxWidth: .infinity, minHeight: 24, alignment: .leading)
                .padding(.horizontal, 8).padding(.vertical, 3)
                .background(light, in: .rect(cornerRadius: 10))
                .contentShape(.rect)
                .onHover { hover.wrappedValue = $0 }
        }
    }
}

struct Panel: View {
    @EnvironmentObject var engine: Engine

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(all ? tr("All monitors", "Todos los monitores") : engine.modelName).font(.system(size: 13, weight: .bold))
                Spacer()
                if engine.busy { ProgressView().controlSize(.mini) }
            }
            .frame(height: 18)
            .section()
            if let now = engine.now {
                if now.monitors.count > 1 && !all { MonitorPicker().pickerStyle(.segmented).labelsHidden().section() }
                VStack(spacing: 6) {
                    if all { brightnesses(now) } else {
                        Title(text: tr("Brightness", "Brillo"), value: "\(now.brightness)")
                        ValueSlider(low: "sun.min.fill", high: "sun.max.fill", label: tr("Brightness", "Brillo"), value: now.brightness, binding: engine.binding(.brightness, now.brightness))
                    }
                    let contrast = all ? now.all(\.contrast) : now.contrast
                    Title(text: tr("Contrast", "Contraste"), value: "\(contrast)").padding(.top, 6)
                    ValueSlider(low: "circle", high: "circle.lefthalf.filled", label: tr("Contrast", "Contraste"), value: contrast,
                                binding: all ? engine.binding(all: .contrast, contrast) : engine.binding(.contrast, contrast))
                }
                .section()
                line
                VStack(spacing: 8) {
                    Title(text: "Local dimming")
                    HStack(spacing: 8) { ForEach(0..<4, content: level) }
                }
                .section()
                line
                VStack(spacing: 0) {
                    let hdr = all ? now.commonHdr : now.hdr
                    Button { all ? engine.askAll(.hdr, hdr == true ? 0 : 1) : engine.hdr.wrappedValue.toggle() } label: {
                        HStack(spacing: 9) {
                            RoundIcon(name: "sparkles.tv.fill", on: hdr == true)
                            Text("HDR")
                            Spacer()
                            Text(hdr == true ? tr("On", "Activado") : tr("Off", "Desactivado")).foregroundStyle(.secondary)
                        }
                    }
                    .disabled(hdr == nil)
                    // One at a time, from the window: all at once could leave no screen to go back with.
                    if !all { inputMenu(now) }
                }
                .buttonStyle(RowStyle())
                .padding(.horizontal, 6).padding(.vertical, 5)
                if engine.problem != nil { Problem().section() }
            } else {
                Missing().section()
            }
            line
            VStack(spacing: 0) {
                Button(tr("Monitor Settings…", "Ajustes del monitor…")) { engine.showWindow() }
                Button(tr("Quit", "Salir")) { NSApp.terminate(nil) }
            }
            .buttonStyle(RowStyle())
            .padding(.horizontal, 6).padding(.vertical, 5)
        }
        .font(.system(size: 13))
        .padding(.vertical, 5)
        // The system's own glass, with nothing on top: a tint makes it look dirty.
        .glassEffect(.regular, in: .rect(cornerRadius: 20))
        .scaleEffect(engine.panelOpen || still ? 1 : 0.86, anchor: engine.panelAnchor)
        .animation(engine.panelOpen ? .spring(duration: 0.34, bounce: 0.28) : .easeIn(duration: 0.16), value: engine.panelOpen)
        .padding(14) // room for the shadow and the bounce
        .frame(width: 328)
        .fixedSize(horizontal: false, vertical: true)
        // Never dimmed: it is only on screen while in use.
        .environment(\.controlActiveState, .key)
    }

    /// Driving all the monitors at once.
    private var all: Bool { engine.panelAll && (engine.now?.monitors.count ?? 0) > 1 }

    /// One slider for each monitor and another that moves them all.
    @ViewBuilder private func brightnesses(_ now: Reading) -> some View {
        Title(text: tr("Brightness", "Brillo"))
        let common = now.all(\.brightness)
        slider(tr("All", "Todos"), common, engine.binding(all: .brightness, common)).fontWeight(.semibold)
        ForEach(Array(now.monitors.enumerated()), id: \.element.key) { i, m in
            slider("Monitor \(i + 1)", m.brightness, Binding(get: { Double(m.brightness) }, set: {
                let v = Int($0.rounded())
                if v != m.brightness { engine.ask(.brightness, UInt32(v), to: [m.key]) }
            }))
            .disabled(!m.answers).opacity(m.answers ? 1 : 0.4)
        }
    }

    private func slider(_ name: String, _ value: Int, _ binding: Binding<Double>) -> some View {
        HStack(spacing: 8) {
            Text(name).font(.system(size: 12)).frame(width: 62, alignment: .leading)
            Slider(value: binding, in: 0...100).labelsHidden()
                .accessibilityLabel(tr("Brightness", "Brillo") + ", " + name).accessibilityValue("\(value)")
            Text("\(value)").font(.system(size: 12)).monospacedDigit().foregroundStyle(.secondary).frame(width: 24, alignment: .trailing)
        }
    }

    private func inputMenu(_ now: Reading) -> some View {
        Menu {
            ForEach(inputs, id: \.code) { i in
                Button { engine.changeInput(i.code) } label: { if i.code == now.input { Label(i.name, systemImage: "checkmark") } else { Text(i.name) } }
            }
        } label: {
            HStack(spacing: 9) {
                RoundIcon(name: "cable.connector", on: false)
                Text(tr("Input", "Entrada"))
                Spacer()
                Text(engine.inputName).foregroundStyle(.secondary)
                Image(systemName: "chevron.right").font(.system(size: 10, weight: .semibold)).foregroundStyle(.secondary)
            }
        }
        .menuStyle(.button).menuIndicator(.hidden)
    }

    private var line: some View { Divider().padding(.horizontal, 14).padding(.vertical, 2) }

    private func level(_ i: Int) -> some View {
        let on = (all ? engine.now?.commonLevel : engine.now?.level) == i
        return Button { all ? engine.askAll(.level, UInt32(i)) : engine.ask(.level, UInt32(i)) } label: {
            VStack(spacing: 5) {
                LevelPicture(level: i).frame(height: 38).clipShape(.rect(cornerRadius: 9))
                    .overlay { RoundedRectangle(cornerRadius: 9).strokeBorder(on ? AnyShapeStyle(.tint) : AnyShapeStyle(.white.opacity(0.18)), lineWidth: on ? 2.5 : 0.5) }
                Text(levels[i]).font(.system(size: 11, weight: on ? .semibold : .regular))
            }
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

private extension View {
    func section() -> some View { padding(.horizontal, 14).padding(.vertical, 7) }
}

/// The monitor, with some zones lit while local dimming is on. It takes the menu bar's colour.
private func menuIcon(on: Bool) -> NSImage {
    let image = NSImage(size: NSSize(width: 20, height: 16), flipped: false) { _ in
        NSColor.black.set()
        let screen = NSBezierPath(roundedRect: NSRect(x: 1.75, y: 4.25, width: 16.5, height: 10.5), xRadius: 2.2, yRadius: 2.2)
        screen.lineWidth = 1.5
        screen.stroke()
        NSBezierPath(roundedRect: NSRect(x: 6, y: 0.75, width: 8, height: 1.5), xRadius: 0.75, yRadius: 0.75).fill()
        if on { NSBezierPath(roundedRect: NSRect(x: 10, y: 6.25, width: 6.25, height: 6.5), xRadius: 0.8, yRadius: 0.8).fill() }
        return true
    }
    image.isTemplate = true
    image.accessibilityDescription = "Xiaomi G Pro 27i"
    return image
}

/// "Reduce motion" in System Settings: it only fades.
@MainActor private var still: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }

private final class FloatingPanel: NSPanel {
    override var canBecomeKey: Bool { true }
    override func cancelOperation(_: Any?) { MenuBar.shared.hide() }
}

@MainActor
final class MenuBar: NSObject {
    static let shared = MenuBar()
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    private var clicks: Any?
    /// What was last asked for; `panelOpen`, which the view follows, comes a moment later.
    private var open = false
    private var closedByClick = Date.distantPast
    private(set) lazy var panel: NSPanel = {
        let p = FloatingPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        let host = NSHostingController(rootView: Panel().environmentObject(Engine.shared))
        host.sizingOptions = .preferredContentSize
        p.contentViewController = host
        p.isOpaque = false
        p.backgroundColor = .clear
        p.hasShadow = false // the glass has its own
        p.level = .popUpMenu
        p.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient]
        p.animationBehavior = .none // ours
        return p
    }()

    func start() {
        item.button?.target = self
        item.button?.action = #selector(toggle)
        item.button?.sendAction(on: [.leftMouseDown, .rightMouseDown])
        update()
    }

    func update() { item.button?.image = menuIcon(on: Engine.shared.now?.monitors.contains { ($0.level ?? 0) > 0 } ?? false) }

    @objc func toggle() {
        if open { return hide() }
        // The icon belongs to another process: a click on it also counts as a click elsewhere, which has
        // just closed the panel. The same click must not open it again.
        if Date().timeIntervalSince(closedByClick) > 0.35 { show() }
    }

    func clickedElsewhere() {
        guard open else { return }
        closedByClick = Date()
        hide()
    }

    private func fade(to alpha: CGFloat, _ time: TimeInterval, then: @escaping @MainActor () -> Void = {}) {
        NSAnimationContext.runAnimationGroup({ context in
            context.duration = time
            panel.animator().alphaValue = alpha
        }, completionHandler: { MainActor.assumeIsolated(then) })
    }

    func show() {
        guard let button = item.button, let bar = button.window else { return }
        open = true
        Engine.shared.refresh()
        panel.contentViewController?.view.layoutSubtreeIfNeeded()
        let size = panel.contentViewController?.view.fittingSize ?? .zero
        let icon = bar.convertToScreen(button.convert(button.bounds, to: nil)), screen = (bar.screen ?? NSScreen.main)?.visibleFrame ?? .zero
        let x = min(max(icon.midX - size.width / 2, screen.minX), screen.maxX - size.width)
        panel.setFrame(NSRect(x: x, y: min(icon.minY, screen.maxY) - size.height + 8, width: size.width, height: size.height), display: true)
        Engine.shared.panelAnchor = UnitPoint(x: (icon.midX - x) / max(size.width, 1), y: 0)
        if !panel.isVisible { panel.alphaValue = 0 }
        panel.makeKeyAndOrderFront(nil)
        fade(to: 1, 0.14)
        // On the next turn, so that the closed state is drawn first.
        DispatchQueue.main.async { Engine.shared.panelOpen = self.open }
        button.highlight(true)
        if let clicks { NSEvent.removeMonitor(clicks) }
        // Clicks in other programs; ours arrive as the panel losing the focus.
        clicks = NSEvent.addGlobalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown]) { _ in MainActor.assumeIsolated { self.clickedElsewhere() } }
    }

    func hide() {
        if let clicks { NSEvent.removeMonitor(clicks) }
        clicks = nil
        guard open else { return }
        open = false
        Engine.shared.panelOpen = false
        // Unless it was opened again in the meantime.
        fade(to: 0, 0.16) { if !self.open { self.panel.orderOut(nil) } }
        item.button?.highlight(false)
    }
}

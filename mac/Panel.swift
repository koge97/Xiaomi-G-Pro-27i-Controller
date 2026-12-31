// The menu bar icon and its panel: a glass card with modules, like Control Center.
import AppKit
import SwiftUI

private struct Module<Content: View>: View {
    var title: String?
    var value: String?
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let title {
                HStack {
                    Text(title).font(.system(size: 13, weight: .semibold))
                    Spacer()
                    if let value { Text(value).font(.system(size: 12)).monospacedDigit().foregroundStyle(.secondary) }
                }
            }
            content
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .module()
    }
}

private extension View {
    /// Inside the card, a plain tone: glass on glass is hard to read.
    func module() -> some View { background(.primary.opacity(0.07), in: .rect(cornerRadius: 18)) }
}

/// A round button that fills with colour when it is on, with its state beside it.
private struct RoundState: View {
    let icon: String
    let title: String
    let state: String
    let on: Bool

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: icon).font(.system(size: 14, weight: .semibold)).foregroundStyle(on ? .white : .primary)
                .frame(width: 34, height: 34)
                .background(on ? AnyShapeStyle(.tint) : AnyShapeStyle(.primary.opacity(0.12)), in: .circle)
            VStack(alignment: .leading, spacing: 1) {
                Text(title).font(.system(size: 13, weight: .semibold))
                Text(state).font(.system(size: 11)).foregroundStyle(.secondary).lineLimit(1)
            }
            Spacer(minLength: 0)
        }
        .contentShape(.rect)
    }
}

struct Panel: View {
    @EnvironmentObject var engine: Engine

    var body: some View {
        VStack(spacing: 10) {
            if let now = engine.now {
                if now.monitors.count > 1 { Module { MonitorPicker().pickerStyle(.segmented).labelsHidden() } }
                Module(title: tr("Brightness", "Brillo"), value: "\(now.brightness)") {
                    ValueSlider(low: "sun.min.fill", high: "sun.max.fill", label: tr("Brightness", "Brillo"), value: now.brightness, binding: engine.binding(.brightness, now.brightness))
                }
                Module(title: tr("Contrast", "Contraste"), value: "\(now.contrast)") {
                    ValueSlider(low: "circle", high: "circle.lefthalf.filled", label: tr("Contrast", "Contraste"), value: now.contrast, binding: engine.binding(.contrast, now.contrast))
                }
                Module(title: "Local dimming") {
                    HStack(spacing: 8) {
                        ForEach(0..<4) { i in
                            Button { engine.ask(.level, UInt32(i)) } label: {
                                VStack(spacing: 5) {
                                    LevelPicture(level: i).frame(height: 38).clipShape(.rect(cornerRadius: 11))
                                        .overlay { RoundedRectangle(cornerRadius: 11).strokeBorder(now.level == i ? AnyShapeStyle(.tint) : AnyShapeStyle(.white.opacity(0.18)), lineWidth: now.level == i ? 2.5 : 0.5) }
                                    Text(levels[i]).font(.system(size: 11, weight: now.level == i ? .semibold : .regular))
                                }
                            }
                            .buttonStyle(.plain)
                            .accessibilityAddTraits(now.level == i ? .isSelected : [])
                        }
                    }
                }
                HStack(spacing: 10) {
                    Button { engine.hdr.wrappedValue.toggle() } label: {
                        RoundState(icon: "sparkles.tv.fill", title: "HDR", state: now.hdr == true ? tr("On", "Activado") : tr("Off", "Desactivado"), on: now.hdr == true)
                    }
                    .buttonStyle(.plain).disabled(now.hdr == nil)
                    .padding(12).module()
                    Menu {
                        ForEach(inputs, id: \.code) { i in
                            Button { engine.changeInput(i.code) } label: { if i.code == now.input { Label(i.name, systemImage: "checkmark") } else { Text(i.name) } }
                        }
                    } label: {
                        RoundState(icon: "cable.connector", title: tr("Input", "Entrada"), state: engine.inputName, on: false)
                    }
                    .menuStyle(.button).buttonStyle(.plain).menuIndicator(.hidden)
                    .padding(12).module()
                }
                if engine.problem != nil { Module { Problem() } }
            } else {
                Module { Missing().padding(.vertical, 8) }
            }
            HStack {
                Button { engine.showWindow() } label: { Label(tr("Settings", "Ajustes"), systemImage: "gearshape").padding(.horizontal, 4) }.foregroundStyle(.primary)
                Spacer()
                if engine.busy { ProgressView().controlSize(.small) }
                Spacer()
                Button { NSApp.terminate(nil) } label: { Image(systemName: "power") }.foregroundStyle(.primary).help(tr("Quit", "Salir")).accessibilityLabel(tr("Quit", "Salir"))
            }
            .buttonStyle(.bordered)
            .buttonBorderShape(.capsule)
            .controlSize(.large)
        }
        .padding(12)
        .glassEffect(.regular.tint(Color(nsColor: .windowBackgroundColor).opacity(0.55)), in: .rect(cornerRadius: 30))
        .scaleEffect(engine.panelOpen || still ? 1 : 0.86, anchor: engine.panelAnchor)
        .animation(engine.panelOpen ? .spring(duration: 0.34, bounce: 0.28) : .easeIn(duration: 0.16), value: engine.panelOpen)
        .padding(12) // room for the shadow and the bounce
        .frame(width: 364)
        .fixedSize(horizontal: false, vertical: true)
        // Never dimmed: it is only on screen while in use.
        .environment(\.controlActiveState, .key)
    }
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

    func update() { item.button?.image = menuIcon(on: (Engine.shared.now?.level ?? 0) > 0) }

    @objc func toggle() { open ? hide() : show() }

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
        panel.setFrame(NSRect(x: x, y: min(icon.minY, screen.maxY) - size.height + 6, width: size.width, height: size.height), display: true)
        Engine.shared.panelAnchor = UnitPoint(x: (icon.midX - x) / max(size.width, 1), y: 0)
        if !panel.isVisible { panel.alphaValue = 0 }
        panel.makeKeyAndOrderFront(nil)
        fade(to: 1, 0.14)
        // On the next turn, so that the closed state is drawn first.
        DispatchQueue.main.async { Engine.shared.panelOpen = self.open }
        button.highlight(true)
        if let clicks { NSEvent.removeMonitor(clicks) }
        // Clicks in other programs; ours arrive as the panel losing the focus.
        clicks = NSEvent.addGlobalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown]) { _ in MainActor.assumeIsolated { self.hide() } }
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

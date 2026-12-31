// The window, laid out like System Settings.
import AppKit
import ServiceManagement
import SwiftUI

enum Page: Int, CaseIterable, Identifiable {
    case image, dimming, input, general, about
    var id: Int { rawValue }

    var title: String {
        switch self {
        case .image: tr("Image", "Imagen")
        case .dimming: "Local dimming"
        case .input: tr("Input", "Entrada")
        case .general: "General"
        case .about: tr("About", "Acerca de")
        }
    }
    var summary: String {
        switch self {
        case .image: tr("Brightness, contrast and HDR of the monitor.", "Brillo, contraste y HDR del monitor.")
        case .dimming: tr("Dims each zone of the backlight on its own, for deeper blacks next to bright lights.", "Atenúa cada zona de la retroiluminación por separado: negros más profundos junto a luces intensas.")
        case .input: tr("Which connection the monitor shows.", "Qué conexión muestra el monitor.")
        case .general: tr("How the app starts, its panel and its language.", "Cómo se inicia la app, su panel y su idioma.")
        case .about: ""
        }
    }
    var icon: String {
        switch self {
        case .image: "sun.max.fill"
        case .dimming: "square.grid.3x3.middle.filled"
        case .input: "cable.connector"
        case .general: "gearshape.fill"
        case .about: "info"
        }
    }
    var color: Color {
        switch self {
        case .image: .blue
        case .dimming: .orange
        case .input: .green
        case .general, .about: .gray
        }
    }
}

struct Badge: View {
    let page: Page
    let size: CGFloat

    var body: some View {
        Image(systemName: page.icon).font(.system(size: size * 0.54, weight: .medium)).foregroundStyle(.white)
            .frame(width: size, height: size)
            .background(page.color.gradient, in: .rect(cornerRadius: size * 0.26))
    }
}

struct MainWindow: View {
    @EnvironmentObject var engine: Engine

    var body: some View {
        NavigationSplitView {
            List(selection: Binding(get: { engine.page }, set: { if let p = $0 { engine.page = p } })) {
                Section {
                    HStack(spacing: 10) {
                        Image(nsImage: NSApp.applicationIconImage).resizable().frame(width: 44, height: 44)
                        VStack(alignment: .leading, spacing: 1) {
                            Text(engine.modelName).fontWeight(.semibold)
                            Text(engine.now == nil ? tr("Not connected", "Sin conexión") : engine.inputName + (engine.now?.hdr == true ? " · HDR" : "")).font(.caption).foregroundStyle(.secondary)
                        }
                    }
                    .padding(.vertical, 4)
                    .selectionDisabled()
                }
                Section { ForEach([Page.image, .dimming, .input], content: row) }
                Section { ForEach([Page.general, .about], content: row) }
            }
            .listStyle(.sidebar)
            .frame(minWidth: 230)
            .navigationSplitViewColumnWidth(min: 230, ideal: 230, max: 230)
            .toolbar(removing: .sidebarToggle)
        } detail: {
            detail.navigationTitle(engine.page.title)
                .scrollBounceBehavior(.basedOnSize)
                .scrollEdgeEffectStyle(.soft, for: .top)
                .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
                .toolbar {
                    ToolbarItem(placement: .primaryAction) {
                        Button { engine.refresh() } label: { Label(tr("Refresh", "Actualizar"), systemImage: "arrow.clockwise") }.disabled(engine.busy)
                    }
                }
        }
        .navigationSplitViewStyle(.balanced)
        .frame(width: 760, height: 580)
    }

    private func row(_ page: Page) -> some View {
        Label { Text(page.title) } icon: { Badge(page: page, size: 20) }.tag(page)
    }

    @ViewBuilder private var detail: some View {
        switch engine.page {
        case .about: AboutPage()
        case .general: Form { Header(page: .general); GeneralPage() }.formStyle(.grouped)
        default:
            if let now = engine.now {
                Form {
                    Header(page: engine.page)
                    if now.monitors.count > 1 { Section {
                        MonitorPicker().pickerStyle(.segmented)
                        LabeledContent {
                            Button(tr("Identify", "Identificar")) { engine.ask(.identify) }.disabled(engine.busy)
                        } label: {
                            Text(tr("Which one is it?", "¿Cuál es?"))
                            Text(tr("Its brightness changes for a second.", "Su brillo cambia durante un segundo."))
                        }
                    } }
                    switch engine.page {
                    case .image: ImagePage(now: now)
                    case .dimming: DimmingPage(now: now)
                    default: InputPage(now: now)
                    }
                    Problem()
                }
                .formStyle(.grouped)
            } else {
                Missing().padding(40).frame(maxHeight: .infinity)
            }
        }
    }
}

struct Header: View {
    let page: Page

    var body: some View {
        Section {
            VStack(spacing: 8) {
                Badge(page: page, size: 56)
                Text(page.title).font(.title2.bold())
                Text(page.summary).foregroundStyle(.secondary).multilineTextAlignment(.center)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 8)
        }
    }
}

struct ImagePage: View {
    @EnvironmentObject var engine: Engine
    let now: Reading

    var body: some View {
        Section {
            slider(tr("Brightness", "Brillo"), .brightness, now.brightness, "sun.min.fill", "sun.max.fill")
            slider(tr("Contrast", "Contraste"), .contrast, now.contrast, "circle", "circle.lefthalf.filled")
        }
        Section {
            Toggle(isOn: engine.hdr) {
                Text(tr("High Dynamic Range", "Alto rango dinámico (HDR)"))
                Text(tr("The screen goes black for a moment when it changes.", "La pantalla se queda en negro un momento al cambiar."))
            }
            .disabled(now.hdr == nil)
        }
    }

    private func slider(_ title: String, _ job: Job, _ value: Int, _ low: String, _ high: String) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text(title)
                Spacer()
                Text("\(value)").monospacedDigit().foregroundStyle(.secondary)
            }
            ValueSlider(low: low, high: high, label: title, value: value, binding: engine.binding(job, value))
        }
        .padding(.vertical, 2)
    }
}

struct DimmingPage: View {
    @EnvironmentObject var engine: Engine
    let now: Reading

    var body: some View {
        Section {
            HStack(spacing: 12) {
                ForEach(0..<4) { i in
                    Button { engine.ask(.level, UInt32(i)) } label: {
                        VStack(spacing: 7) {
                            LevelPicture(level: i).aspectRatio(16 / 10, contentMode: .fit).clipShape(.rect(cornerRadius: 10))
                                .padding(3)
                                .overlay { RoundedRectangle(cornerRadius: 13).strokeBorder(.tint, lineWidth: now.level == i ? 3 : 0) }
                            Text(levels[i]).fontWeight(now.level == i ? .semibold : .regular)
                        }
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(now.level == i ? .isSelected : [])
                }
            }
            .padding(.vertical, 6)
        }
        Section {
            Toggle(isOn: Binding(get: { engine.keeps }, set: { engine.setKeeps($0) })) {
                Text(tr("Keep my level", "Mantener mi nivel"))
                Text(tr("The monitor forgets it when it sleeps or HDR changes.", "El monitor lo olvida al suspenderse o al cambiar el HDR.")
                    + (now.monitors.count > 1 ? tr(" The same level is kept on all your monitors.", " Se mantiene el mismo nivel en todos tus monitores.") : ""))
            }
            if engine.keeps {
                kept(tr("In SDR", "En SDR"), false, engine.keptSdr)
                kept(tr("In HDR", "En HDR"), true, engine.keptHdr)
            }
        }
    }

    private func kept(_ title: String, _ hdr: Bool, _ level: Int) -> some View {
        Picker(title, selection: Binding(get: { level }, set: { engine.keep(hdr: hdr, $0) })) {
            ForEach(0..<4) { Text(levels[$0]).tag($0) }
        }
    }
}

struct InputPage: View {
    @EnvironmentObject var engine: Engine
    let now: Reading

    var body: some View {
        Section {
            ForEach(inputs, id: \.code) { i in
                Button { engine.changeInput(i.code) } label: {
                    HStack {
                        Image(systemName: i.name.hasPrefix("HDMI") ? "cable.connector.horizontal" : "display").foregroundStyle(.secondary).frame(width: 24)
                        Text(i.name)
                        Spacer()
                        if i.code == now.input { Image(systemName: "checkmark").fontWeight(.semibold).foregroundStyle(.tint) }
                    }
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
            }
        } footer: {
            Text(tr("If nothing is connected there, go back with the monitor's joystick.", "Si no hay nada conectado ahí, vuelve con el joystick del monitor.")).foregroundStyle(.secondary)
        }
    }
}

struct GeneralPage: View {
    @EnvironmentObject var engine: Engine

    var body: some View {
        Section {
            Toggle(tr("Open at login", "Abrir al iniciar sesión"), isOn: Binding(get: { SMAppService.mainApp.status == .enabled }, set: setLogin))
            if let problem = engine.loginProblem { Text(problem).foregroundStyle(.orange) }
        }
        Section {
            Picker(selection: Binding(get: { engine.panelAll }, set: { engine.setPanelAll($0) })) {
                Text(tr("All monitors at once", "Todos los monitores a la vez")).tag(true)
                Text(tr("One at a time, with a selector", "Uno a la vez, con selector")).tag(false)
            } label: {
                Text(tr("The menu bar panel controls", "El panel de la barra controla"))
                Text(tr("With several Xiaomi connected.", "Con varios Xiaomi conectados."))
            }
        }
        Section {
            Picker(tr("Language", "Idioma"), selection: Binding(get: { engine.language }, set: { engine.setLanguage($0) })) {
                Text(tr("Same as macOS", "El de macOS")).tag(0)
                Text("English").tag(1)
                Text("Español").tag(2)
            }
        }
    }

    private func setLogin(_ on: Bool) {
        do {
            try on ? SMAppService.mainApp.register() : SMAppService.mainApp.unregister()
            engine.loginProblem = nil
        } catch {
            engine.loginProblem = error.localizedDescription
        }
    }
}

struct AboutPage: View {
    @EnvironmentObject var engine: Engine
    private let project = "https://github.com/koge97/Xiaomi-G-Pro-27i-Controller"

    var body: some View {
        // Scrolls like the other pages, so that the title bar looks the same.
        ScrollView {
            VStack(spacing: 8) {
                Image(nsImage: NSApp.applicationIconImage).resizable().frame(width: 128, height: 128)
                Text("Xiaomi G Pro 27i Controller").font(.title.bold())
                Text(tr("Version", "Versión") + " " + (Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "")).foregroundStyle(.secondary)
                Text(tr("Created by Koge", "Creado por Koge")).padding(.top, 4)
                GlassEffectContainer {
                    HStack(spacing: 10) {
                        Link("GitHub", destination: URL(string: "https://github.com/koge97")!)
                        Link(tr("Project", "Proyecto"), destination: URL(string: project)!)
                        Link(tr("Licenses", "Licencias"), destination: URL(string: project + "/tree/main/licenses")!)
                        Button(engine.copied ? tr("Copied", "Copiado") : tr("Copy Diagnostics", "Copiar diagnóstico")) { engine.copyDiagnostics() }
                    }
                    .buttonStyle(.glass)
                    .controlSize(.large)
                }
                .padding(.top, 14)
                Text(tr("Free software (GPL 3.0). Not affiliated with Xiaomi.", "Software libre (GPL 3.0). Sin relación con Xiaomi.")).font(.caption).foregroundStyle(.secondary).padding(.top, 12)
            }
            .frame(maxWidth: .infinity)
            .padding(.top, 60)
        }
    }
}

@MainActor
final class WindowKeeper: NSObject, NSWindowDelegate {
    static let shared = WindowKeeper()
    private(set) lazy var window: NSWindow = {
        let host = NSHostingController(rootView: MainWindow().environmentObject(Engine.shared))
        host.sceneBridgingOptions = [.title, .toolbars]
        let w = NSWindow(contentViewController: host)
        w.styleMask = [.titled, .closable, .miniaturizable, .fullSizeContentView]
        w.toolbarStyle = .unified
        w.titlebarSeparatorStyle = .none // automatic, it comes and goes from page to page
        w.title = Engine.shared.page.title
        w.setContentSize(NSSize(width: 760, height: 580))
        w.isReleasedWhenClosed = false
        w.delegate = self
        w.collectionBehavior = [.fullScreenNone]
        w.standardWindowButton(.zoomButton)?.isEnabled = false
        w.center()
        return w
    }()

    /// The Dock icon is there only while the window is.
    func show() {
        MenuBar.shared.hide()
        NSApp.setActivationPolicy(.regular)
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        Engine.shared.refresh()
    }

    func windowWillClose(_: Notification) { NSApp.setActivationPolicy(.accessory) }
}

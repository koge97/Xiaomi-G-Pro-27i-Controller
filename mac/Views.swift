// The menu bar panel and the window.
import ServiceManagement
import SwiftUI

/// A 0-100 value. It is sent while dragging: the engine skips what it has no time for.
struct ValueSlider: View {
    let icon: String
    let label: String
    let value: Int
    let send: (Int) -> Void

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: icon).foregroundStyle(.secondary).frame(width: 18)
            Slider(value: Binding(get: { Double(value) }, set: { if Int($0.rounded()) != value { send(Int($0.rounded())) } }), in: 0...100)
                .accessibilityLabel(label)
            Text("\(value)").monospacedDigit().foregroundStyle(.secondary).frame(width: 28, alignment: .trailing)
        }
    }
}

struct LevelPicker: View {
    @EnvironmentObject var engine: Engine

    var body: some View {
        Picker("Local dimming", selection: Binding(get: { engine.now?.level ?? -1 }, set: { engine.ask(.level, UInt32($0)) })) {
            ForEach(0..<4) { Text(levels[$0]).tag($0) }
        }
        .pickerStyle(.segmented)
        .labelsHidden()
    }
}

struct MonitorPicker: View {
    @EnvironmentObject var engine: Engine

    var body: some View {
        if let now = engine.now, now.monitors.count > 1 {
            Picker(tr("Monitor", "Monitor"), selection: Binding(get: { now.key }, set: { engine.choose($0) })) {
                ForEach(Array(now.monitors.enumerated()), id: \.element) { i, m in Text("Monitor \(i + 1)").tag(m.key) }
            }
        }
    }
}

// ---------------------------------------------------------------- Panel

private struct Card<Content: View>: View {
    var title: String?
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let title { Text(title).font(.subheadline.weight(.semibold)) }
            content
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(.quaternary.opacity(0.5), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }
}

struct Panel: View {
    @EnvironmentObject var engine: Engine

    var body: some View {
        VStack(spacing: 10) {
            HStack {
                Text(engine.now?.monitors.first { $0.key == engine.now?.key }?.name ?? "Xiaomi G Pro 27i").font(.headline)
                Spacer()
                if engine.busy { ProgressView().controlSize(.small) }
            }
            .padding(.horizontal, 4)
            .frame(height: 20)
            if let now = engine.now {
                MonitorPicker().pickerStyle(.segmented).labelsHidden()
                Card(title: tr("Brightness", "Brillo")) {
                    ValueSlider(icon: "sun.max.fill", label: tr("Brightness", "Brillo"), value: now.brightness) { engine.ask(.brightness, UInt32($0)) }
                }
                Card(title: tr("Contrast", "Contraste")) {
                    ValueSlider(icon: "circle.lefthalf.filled", label: tr("Contrast", "Contraste"), value: now.contrast) { engine.ask(.contrast, UInt32($0)) }
                }
                Card(title: "Local dimming") { LevelPicker() }
                HStack(spacing: 10) {
                    Card {
                        Toggle("HDR", isOn: Binding(get: { now.hdr ?? false }, set: { engine.ask(.hdr, $0 ? 1 : 0) }))
                            .toggleStyle(.switch).controlSize(.small).disabled(now.hdr == nil).frame(height: 22)
                    }
                    .frame(width: 110)
                    Card {
                        Menu(inputs.first { $0.code == now.input }?.name ?? tr("Input", "Entrada")) {
                            ForEach(inputs, id: \.code) { i in Button(i.name) { engine.changeInput(i.code) } }
                        }
                        .menuStyle(.borderlessButton).frame(height: 22)
                    }
                }
            } else {
                Card { Missing() }
            }
            if engine.now != nil, let problem = engine.problem {
                Label(problem, systemImage: "exclamationmark.triangle.fill").font(.caption).foregroundStyle(.orange)
                    .fixedSize(horizontal: false, vertical: true)
            }
            HStack {
                Button(tr("Settings…", "Ajustes…")) { engine.showWindow() }
                Spacer()
                Button(tr("Quit", "Salir")) { NSApp.terminate(nil) }
            }
            .buttonStyle(.borderless)
            .padding(.horizontal, 4)
        }
        .padding(12)
        .frame(width: 300)
        .onAppear { engine.refresh() }
    }
}

struct Missing: View {
    @EnvironmentObject var engine: Engine

    var body: some View {
        VStack(spacing: 10) {
            Image(systemName: "display").font(.system(size: 34, weight: .light)).foregroundStyle(.secondary)
            Text(engine.problem ?? tr("Looking for the monitor…", "Buscando el monitor…")).multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
            Button(tr("Try Again", "Reintentar")) { engine.refresh() }.disabled(engine.busy)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 8)
    }
}

// ---------------------------------------------------------------- Window

struct MainWindow: View {
    @EnvironmentObject var engine: Engine

    var body: some View {
        TabView(selection: $engine.tab) {
            MonitorPage().tabItem { Label("Monitor", systemImage: "display") }.tag(0)
            GeneralPage().tabItem { Label("General", systemImage: "gearshape") }.tag(1)
            AboutPage().tabItem { Label(tr("About", "Acerca de"), systemImage: "info.circle") }.tag(2)
        }
        .frame(width: 480, height: 500)
        .onAppear { NSApp.setActivationPolicy(.regular) }
        .onDisappear { NSApp.setActivationPolicy(.accessory) }
    }
}

struct MonitorPage: View {
    @EnvironmentObject var engine: Engine

    var body: some View {
        if let now = engine.now {
            Form {
                if now.monitors.count > 1 { MonitorPicker() }
                Section(tr("Image", "Imagen")) {
                    LabeledContent(tr("Brightness", "Brillo")) {
                        ValueSlider(icon: "sun.max", label: tr("Brightness", "Brillo"), value: now.brightness) { engine.ask(.brightness, UInt32($0)) }.frame(width: 270)
                    }
                    LabeledContent(tr("Contrast", "Contraste")) {
                        ValueSlider(icon: "circle.lefthalf.filled", label: tr("Contrast", "Contraste"), value: now.contrast) { engine.ask(.contrast, UInt32($0)) }.frame(width: 270)
                    }
                    Toggle("HDR", isOn: Binding(get: { now.hdr ?? false }, set: { engine.ask(.hdr, $0 ? 1 : 0) })).disabled(now.hdr == nil)
                }
                Section {
                    LevelPicker()
                    Toggle(isOn: Binding(get: { engine.keeps }, set: { engine.setKeeps($0) })) {
                        Text(tr("Keep my level", "Mantener mi nivel"))
                        Text(tr("The monitor forgets it when it sleeps or HDR changes.", "El monitor lo olvida al suspenderse o al cambiar el HDR."))
                    }
                    if engine.keeps {
                        KeptPicker(title: tr("In SDR", "En SDR"), hdr: false, level: engine.keptSdr)
                        KeptPicker(title: tr("In HDR", "En HDR"), hdr: true, level: engine.keptHdr)
                    }
                } header: {
                    Text("Local dimming")
                } footer: {
                    if let problem = engine.problem { Text(problem).foregroundStyle(.orange) }
                }
                Section {
                    Picker(tr("Input", "Entrada"), selection: Binding(get: { now.input }, set: { engine.changeInput($0) })) {
                        ForEach(inputs, id: \.code) { Text($0.name).tag($0.code) }
                    }
                }
            }
            .formStyle(.grouped)
        } else {
            Missing().padding(40)
        }
    }
}

struct KeptPicker: View {
    @EnvironmentObject var engine: Engine
    let title: String
    let hdr: Bool
    let level: Int

    var body: some View {
        Picker(title, selection: Binding(get: { level }, set: { engine.keep(hdr: hdr, $0) })) {
            ForEach(0..<4) { Text(levels[$0]).tag($0) }
        }
    }
}

struct GeneralPage: View {
    @EnvironmentObject var engine: Engine

    var body: some View {
        Form {
            Section {
                Toggle(tr("Open at login", "Abrir al iniciar sesión"), isOn: Binding(get: { SMAppService.mainApp.status == .enabled }, set: setLogin))
                Picker(tr("Language", "Idioma"), selection: Binding(get: { engine.language }, set: { engine.setLanguage($0) })) {
                    Text(tr("Same as macOS", "El de macOS")).tag(0)
                    Text("English").tag(1)
                    Text("Español").tag(2)
                }
            } footer: {
                if let problem = engine.loginProblem { Text(problem).foregroundStyle(.orange) }
            }
        }
        .formStyle(.grouped)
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
        VStack(spacing: 10) {
            Image(nsImage: NSApp.applicationIconImage).resizable().frame(width: 112, height: 112)
            Text("Xiaomi G Pro 27i Controller").font(.title2.weight(.semibold))
            Text(tr("Version", "Versión") + " " + (Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "")).foregroundStyle(.secondary)
            Text(tr("Created by Koge", "Creado por Koge")).padding(.top, 6)
            HStack {
                Link("GitHub", destination: URL(string: "https://github.com/koge97")!)
                Text("·").foregroundStyle(.secondary)
                Link(tr("Project", "Proyecto"), destination: URL(string: project)!)
                Text("·").foregroundStyle(.secondary)
                Link(tr("Licenses", "Licencias"), destination: URL(string: project + "/tree/main/licenses")!)
            }
            Button(engine.copied ? tr("Copied", "Copiado") : tr("Copy Diagnostics", "Copiar diagnóstico")) {
                engine.copyDiagnostics()
            }
            .padding(.top, 8)
            Text(tr("Free software (GPL 3.0). Not affiliated with Xiaomi.", "Software libre (GPL 3.0). Sin relación con Xiaomi.")).font(.caption).foregroundStyle(.secondary).padding(.top, 6)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

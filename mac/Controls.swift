// Pieces shared by the panel and the window.
import SwiftUI

extension Engine {
    func binding(_ job: Job, _ value: Int) -> Binding<Double> {
        Binding(get: { Double(value) }, set: { let v = Int($0.rounded()); if v != value { self.ask(job, UInt32(v)) } })
    }
    /// The same for all the monitors.
    func binding(all job: Job, _ value: Int) -> Binding<Double> {
        Binding(get: { Double(value) }, set: { let v = Int($0.rounded()); if v != value { self.askAll(job, UInt32(v)) } })
    }
    func askAll(_ job: Job, _ value: UInt32) { ask(job, value, to: now?.answering.map(\.key) ?? []) }
    var hdr: Binding<Bool> { Binding(get: { self.now?.hdr ?? false }, set: { self.ask(.hdr, $0 ? 1 : 0) }) }
    var modelName: String { now?.monitors.first { $0.key == now?.key }?.name ?? "Xiaomi G Pro 27i" }
    var inputName: String { inputs.first { $0.code == now?.input }?.name ?? tr("Unknown input", "Entrada desconocida") }
}

/// A 0-100 value. It is sent while dragging: the engine skips what it has no time for.
struct ValueSlider: View {
    let low: String
    let high: String
    let label: String
    let value: Int
    let binding: Binding<Double>

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: low).foregroundStyle(.secondary).font(.system(size: 11))
            Slider(value: binding, in: 0...100).labelsHidden().accessibilityLabel(label).accessibilityValue("\(value)")
            Image(systemName: high).foregroundStyle(.secondary).font(.system(size: 15))
        }
    }
}

/// What each level does: a light on black. The more zones follow the picture, the less light leaks around it.
struct LevelPicture: View {
    let level: Int

    var body: some View {
        Canvas { context, size in
            let center = CGPoint(x: size.width * 0.5, y: size.height * 0.5), r = min(size.width, size.height)
            let leak = [0.34, 0.2, 0.1, 0.0][level], reach = [1.6, 1.15, 0.8, 0.52][level]
            context.fill(Path(CGRect(origin: .zero, size: size)), with: .color(Color(red: leak * 0.8, green: leak * 0.86, blue: leak)))
            let glow = Gradient(colors: [Color(red: 1, green: 0.78, blue: 0.42).opacity(0.9), Color(red: 0.9, green: 0.45, blue: 0.3).opacity(0.25), .clear])
            context.fill(Path(CGRect(origin: .zero, size: size)), with: .radialGradient(glow, center: center, startRadius: r * 0.12, endRadius: r * reach * 0.62))
            let sun = CGRect(x: center.x - r * 0.17, y: center.y - r * 0.17, width: r * 0.34, height: r * 0.34)
            context.fill(Path(ellipseIn: sun), with: .color(Color(red: 1, green: 0.97, blue: 0.88)))
        }
        .accessibilityHidden(true)
    }
}

struct MonitorPicker: View {
    @EnvironmentObject var engine: Engine

    var body: some View {
        if let now = engine.now, now.monitors.count > 1 {
            Picker("Monitor", selection: Binding(get: { now.key }, set: { engine.choose($0) })) {
                ForEach(Array(now.monitors.enumerated()), id: \.element) { i, m in Text("Monitor \(i + 1)").tag(m.key).selectionDisabled(!m.answers) }
            }
        }
    }
}

struct Missing: View {
    @EnvironmentObject var engine: Engine

    var body: some View {
        VStack(spacing: 12) {
            if engine.problem == nil { ProgressView() } else { Image(systemName: "display.trianglebadge.exclamationmark").font(.system(size: 34, weight: .light)).foregroundStyle(.secondary) }
            Text(engine.problem ?? tr("Looking for the monitor…", "Buscando el monitor…")).multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
            if engine.problem != nil { Button(tr("Try Again", "Reintentar")) { engine.refresh() }.buttonStyle(.glass).disabled(engine.busy) }
        }
        .frame(maxWidth: .infinity)
    }
}

struct Problem: View {
    @EnvironmentObject var engine: Engine

    var body: some View {
        if engine.now != nil, let problem = engine.problem {
            Label(problem, systemImage: "exclamationmark.triangle.fill").font(.callout).foregroundStyle(.orange)
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

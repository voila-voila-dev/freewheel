import SwiftUI

/// A button as wide as the screen. Busy, it keeps its place and takes no other touch.
struct ActionButton: View {
    enum Emphasis {
        case solid, outline
    }

    let label: LocalizedStringResource
    var emphasis = Emphasis.solid
    var tone = Tone.neutral
    var isBusy = false
    let act: () -> Void

    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        Button {
            closeKeyboard()
            act()
        } label: {
            Text(label)
                .font(.body.weight(.semibold))
                .multilineTextAlignment(.center)
                .opacity(isBusy ? 0 : 1)
                .overlay {
                    if isBusy { ProgressView().tint(ink) }
                }
                .padding(.horizontal, Space.xl)
                .padding(.vertical, Space.sm)
                .frame(maxWidth: .infinity, minHeight: Height.action)
                .foregroundStyle(ink)
                .background(emphasis == .solid ? tone.solid : .clear, in: .capsule)
                .overlay {
                    if emphasis == .outline { Capsule().strokeBorder(Palette.edge, lineWidth: 1.5) }
                }
                .contentShape(.capsule)
        }
        .buttonStyle(Pressed())
        .opacity(isEnabled ? 1 : 0.45)
        .allowsHitTesting(!isBusy)
        .accessibilityIdentifier(label.key)
    }

    /// Left open, it would come back with the screen when somebody goes back to it, over this very button.
    private func closeKeyboard() {
        UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
    }

    private var ink: Color {
        emphasis == .solid ? tone.onSolid : tone.ink
    }
}

private struct Pressed: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.98 : 1)
            .opacity(configuration.isPressed ? 0.7 : 1)
            .animation(.snappy(duration: 0.15), value: configuration.isPressed)
    }
}

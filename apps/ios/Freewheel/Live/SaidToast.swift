import SwiftUI

/// What was just done, for a moment.
struct SaidToast: View {
    private static let staysFor = Duration.seconds(3.5)

    @Environment(Navigation.self) private var navigation

    var body: some View {
        ZStack {
            if let said = navigation.said {
                Label { Text(said.text) } icon: { Image(systemName: "checkmark.circle.fill") }
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(Palette.background)
                    .padding(.horizontal, Space.lg)
                    .padding(.vertical, Space.md)
                    .background(Palette.foreground, in: .capsule)
                    .padding(.horizontal, Space.lg)
                    // Clear of the button at the foot.
                    .padding(.bottom, Height.action + 2 * Space.md + Space.md)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
                    .task(id: said.id) {
                        AccessibilityNotification.Announcement(String(localized: said.text)).post()
                        try? await Task.sleep(for: Self.staysFor)
                        if !Task.isCancelled { navigation.forget(said) }
                    }
            }
        }
        .animation(.snappy, value: navigation.said?.id)
        .sensoryFeedback(.success, trigger: navigation.said?.id) { $1 != nil }
    }
}

import SwiftUI

/// What just happened, what happens next, and the way on. There is no way back: it is done.
struct DoneLayout: View {
    let title: Text
    let next: Text
    let label: LocalizedStringResource
    let goOn: () -> Void

    @State private var isSeen = false

    var body: some View {
        VStack(spacing: Space.lg) {
            Image(systemName: "checkmark")
                .font(.largeTitle.bold())
                .foregroundStyle(Tone.success.onSolid)
                .frame(width: 80, height: 80)
                .background(Tone.success.solid, in: .circle)
                .accessibilityHidden(true)
            title.font(.title.bold()).accessibilityAddTraits(.isHeader)
            next.font(.body).foregroundStyle(Palette.mutedForeground)
        }
        .multilineTextAlignment(.center)
        .padding(Space.xl)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Palette.background)
        .safeAreaInset(edge: .bottom) {
            ActionButton(label: label, act: goOn).padding(.horizontal, Space.lg).padding(.vertical, Space.md)
        }
        .navigationBarBackButtonHidden()
        .toolbar(.hidden, for: .tabBar)
        .sensoryFeedback(.success, trigger: isSeen)
        .onAppear { isSeen = true }
    }
}

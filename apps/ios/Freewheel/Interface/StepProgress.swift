import SwiftUI

/// Where a flow stands.
struct StepProgress: View {
    let step: Int
    let total: Int

    var body: some View {
        VStack(alignment: .leading, spacing: Space.sm) {
            Text(.stepOf(step: step, total: total))
                .font(.subheadline)
                .foregroundStyle(Palette.mutedForeground)
            HStack(spacing: Space.xs) {
                ForEach(0..<total, id: \.self) { index in
                    Capsule().fill(index < step ? Palette.foreground : Palette.muted).frame(height: 6)
                }
            }
            .accessibilityHidden(true)
        }
    }
}

import SwiftUI

/// A state, in one word and one colour everywhere it appears.
struct StatusBadge: View {
    let label: LocalizedStringResource
    var tone = Tone.neutral
    var isSolid = false

    var body: some View {
        Text(label)
            .font(.subheadline.weight(.semibold))
            .foregroundStyle(isSolid ? tone.onSolid : tone.ink)
            .padding(.horizontal, 10)
            .padding(.vertical, 3)
            .background(isSolid ? tone.solid : tone.soft, in: .capsule)
            .accessibilityIdentifier("is-\(label.key)")
    }
}

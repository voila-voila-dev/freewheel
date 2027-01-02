import SwiftUI

/// Something to know before acting.
struct Banner: View {
    let symbol: String
    var tone = Tone.neutral
    let text: Text
    /// Touched, it opens something.
    var leadsOn = false

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.md) {
            Image(systemName: symbol).accessibilityHidden(true)
            text.multilineTextAlignment(.leading).frame(maxWidth: .infinity, alignment: .leading)
            if leadsOn { Image(systemName: "chevron.right").font(.footnote.bold()).accessibilityHidden(true) }
        }
        .font(.subheadline.weight(.medium))
        .foregroundStyle(tone.ink)
        .padding(Space.lg)
        .background(tone.soft, in: .rect(cornerRadius: Radius.surface))
        .accessibilityElement(children: .combine)
    }
}

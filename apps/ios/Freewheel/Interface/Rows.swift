import SwiftUI

/// Rows that belong together, in one card.
struct RowGroup<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        Group(subviews: content) { rows in
            if !rows.isEmpty {
                VStack(spacing: 0) {
                    ForEach(rows) { row in
                        if row.id != rows.first?.id {
                            Palette.border.frame(height: 1).padding(.leading, Space.lg)
                        }
                        row
                    }
                }
                .cardSurface()
            }
        }
    }
}

extension View {
    func cardSurface() -> some View {
        background(Palette.card, in: .rect(cornerRadius: Radius.surface))
            .overlay { RoundedRectangle(cornerRadius: Radius.surface).strokeBorder(Palette.border) }
    }
}

struct IconTile: View {
    let symbol: String
    var tone = Tone.neutral

    var body: some View {
        Image(systemName: symbol)
            .font(.body.weight(.medium))
            .foregroundStyle(tone.ink)
            .frame(width: Height.tile, height: Height.tile)
            .background(tone.soft, in: .rect(cornerRadius: Radius.tile))
            .accessibilityHidden(true)
    }
}

/// What a row says: an icon, a title, and where it stands.
struct RowLabel: View {
    enum End {
        case chevron, check, none
    }

    var symbol: String?
    var tone = Tone.neutral
    let title: Text
    var value: Text?
    var valueTone: Tone?
    var end = End.chevron

    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        HStack(spacing: Space.md) {
            if let symbol { IconTile(symbol: symbol, tone: tone) }
            let layout =
                textSize.isAccessibilitySize
                ? AnyLayout(VStackLayout(alignment: .leading)) : AnyLayout(HStackLayout(spacing: Space.sm))
            layout {
                title
                    .font(.body.weight(.semibold))
                    .foregroundStyle(Palette.foreground)
                    .frame(maxWidth: .infinity, alignment: .leading)
                value
                    .font(.subheadline)
                    .foregroundStyle(valueTone?.ink ?? Palette.mutedForeground)
                    .lineLimit(textSize.isAccessibilitySize ? nil : 1)
            }
            switch end {
            case .chevron: mark("chevron.right", Palette.mutedForeground)
            case .check: mark("checkmark", Palette.foreground)
            case .none: EmptyView()
            }
        }
        .multilineTextAlignment(.leading)
        .padding(.horizontal, Space.lg)
        .padding(.vertical, Space.sm)
        .frame(minHeight: Height.row)
        .contentShape(.rect)
        .accessibilityElement(children: .combine)
    }

    private func mark(_ symbol: String, _ color: Color) -> some View {
        Image(systemName: symbol)
            .font(.footnote.weight(.bold))
            .foregroundStyle(color)
            .accessibilityHidden(true)
    }
}

/// A row that answers the screen's question.
struct ChoiceRow: View {
    let title: Text
    let isChosen: Bool
    let choose: () -> Void

    var body: some View {
        Button(action: choose) {
            RowLabel(title: title, end: isChosen ? .check : .none)
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}

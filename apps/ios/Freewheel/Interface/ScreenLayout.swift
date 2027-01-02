import SwiftUI

/// Every screen: what it says, then at its foot, under the thumb, its one action and at most one other.
struct ScreenLayout<Content: View, Actions: View>: View {
    @ViewBuilder let content: Content
    @ViewBuilder let actions: Actions

    var body: some View {
        ScrollViewReader { scroller in
            ScrollView {
                VStack(alignment: .leading, spacing: Space.xl) { content }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, Space.lg)
                    .padding(.vertical, Space.md)
            }
            .environment(\.scroller, scroller)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(Palette.background)
        .safeAreaInset(edge: .bottom, spacing: 0) {
            Group(subviews: actions) { buttons in
                if !buttons.isEmpty {
                    VStack(spacing: Space.sm) { buttons }
                        .padding(.horizontal, Space.lg)
                        .padding(.vertical, Space.md)
                        .background(Palette.background)
                        .overlay(alignment: .top) { Palette.border.frame(height: 1) }
                }
            }
        }
    }
}

extension EnvironmentValues {
    /// Brings a part of the screen into sight.
    @Entry var scroller: ScrollViewProxy?
}

extension ScreenLayout where Actions == EmptyView {
    /// A list or a record with nothing to do but open what it names.
    init(@ViewBuilder content: () -> Content) {
        self.init(content: content, actions: { EmptyView() })
    }
}

/// The screen's question or sentence, and why it is asked.
struct Headline: View {
    let title: Text
    var why: Text?

    var body: some View {
        VStack(alignment: .leading, spacing: Space.sm) {
            title.font(.title.bold()).accessibilityAddTraits(.isHeader)
            why?.font(.body).foregroundStyle(Palette.mutedForeground)
        }
        .fixedSize(horizontal: false, vertical: true)
    }
}

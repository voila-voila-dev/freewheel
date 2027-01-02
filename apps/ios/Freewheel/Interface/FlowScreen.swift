import SwiftUI

extension View {
    /// A screen that is only about its one action: the tabs step aside, *Private* stays.
    func flowScreen() -> some View {
        navigationBarTitleDisplayMode(.inline)
            .toolbar(.hidden, for: .tabBar)
            .privateAtHand()
    }
}

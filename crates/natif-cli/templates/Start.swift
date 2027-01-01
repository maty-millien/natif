import Foundation
import Natif
{{imports}}

@objc(NatifStart)
final class Start: NSObject {
    @MainActor @objc static func start() {
        {{starts}}
    }
}

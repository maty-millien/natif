import Natif
import UIKit

public func start(_ native: Native) {
    native.function("batteryLevel") { () -> Float in
        UIDevice.current.isBatteryMonitoringEnabled = true
        return UIDevice.current.batteryLevel
    }
    native.events("batteryChanges") { (send: @escaping (Float) -> Void) in
        UIDevice.current.isBatteryMonitoringEnabled = true
        let observer = NotificationCenter.default.addObserver(
            forName: UIDevice.batteryLevelDidChangeNotification, object: nil, queue: .main
        ) { _ in send(UIDevice.current.batteryLevel) }
        return { NotificationCenter.default.removeObserver(observer) }
    }
}

import UIKit

@objc(NatifSlider)
final class NatifSlider: UIView {
    private let slider = UISlider()

    @objc var send: ((String) -> Void)?

    @objc var value: String {
        get { String(slider.value) }
        set { slider.value = Float(newValue) ?? 0 }
    }

    override init(frame: CGRect) {
        super.init(frame: frame)
        slider.frame = bounds
        slider.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        slider.addAction(UIAction { [unowned self] _ in send?(value) }, for: .valueChanged)
        addSubview(slider)
    }

    required init?(coder: NSCoder) {
        fatalError()
    }
}

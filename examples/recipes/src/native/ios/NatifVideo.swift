import AVKit

@objc(NatifVideo)
final class NatifVideo: UIView {
    private let controller = AVPlayerViewController()

    @objc var send: ((String) -> Void)?

    @objc var value = "" {
        didSet {
            guard value != oldValue, let url = URL(string: value) else { return }
            let item = AVPlayerItem(url: url)
            controller.player = AVPlayer(playerItem: item)
            NotificationCenter.default.removeObserver(self)
            NotificationCenter.default.addObserver(
                self, selector: #selector(ended), name: AVPlayerItem.didPlayToEndTimeNotification, object: item)
        }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        guard window != nil else {
            controller.player?.pause()
            return
        }
        guard controller.parent == nil else { return }
        var responder = next
        while responder != nil, !(responder is UIViewController) {
            responder = responder?.next
        }
        guard let parent = responder as? UIViewController else { return }
        parent.addChild(controller)
        controller.view.frame = bounds
        controller.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        addSubview(controller.view)
        controller.didMove(toParent: parent)
    }

    @objc private func ended() {
        send?("ended")
    }
}

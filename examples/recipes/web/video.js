customElements.define("natif-video", class extends HTMLElement {
  static observedAttributes = ["value"];

  video = document.createElement("video");

  constructor() {
    super();
    Object.assign(this.video, { controls: true, playsInline: true, preload: "metadata" });
    this.video.style.cssText = "display: block; width: 100%; height: 100%; background: black";
    this.video.onended = () =>
      this.dispatchEvent(new CustomEvent("send", { detail: "ended", bubbles: true }));
    this.attachShadow({ mode: "open" }).append(this.video);
  }

  attributeChangedCallback(name, old, value) {
    if (value !== old) this.video.src = value;
  }

  disconnectedCallback() {
    this.video.pause();
  }
});

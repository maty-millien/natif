customElements.define("natif-slider", class extends HTMLElement {
  static observedAttributes = ["value"];

  input = Object.assign(document.createElement("input"), { type: "range", max: 1, step: "any" });

  connectedCallback() {
    this.input.style.width = "100%";
    this.input.oninput = () =>
      this.dispatchEvent(new CustomEvent("send", { detail: this.input.value, bubbles: true }));
    this.append(this.input);
  }

  attributeChangedCallback(name, old, value) {
    this.input.value = value;
  }
});

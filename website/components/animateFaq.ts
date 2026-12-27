import { gsap } from "gsap";
import { reveal } from "./motionTools";

export function animateFaq(root: HTMLElement, signal: AbortSignal) {
  reveal(".scout").from(".scout span", {
    y: 18, rotation: -32, scale: .45, opacity: 0, stagger: .22, ease: "back.out(1.35)",
  }, .3);
  reveal(".questions")
    .from(".questions details", { y: 12, stagger: .075, duration: .72, clearProps: "transform" })
    .from(".expand svg", { scale: .9, transformOrigin: "center", stagger: .075 }, .2);

  root.querySelectorAll(".questions details").forEach(element => {
    const item = element as HTMLDetailsElement;
    const summary = item.querySelector("summary")!;
    // Keep details open through the closing animation. A fractional grid row
    // tracks the actual height of the text even as it wraps on resize.
    let expanded = item.open;
    const toggle = gsap.timeline({
      paused: true,
      onReverseComplete: () => { if (!expanded) item.open = false; },
    })
      .fromTo(item.querySelector(".answer"), { "--answer-size": "0fr" },
        { "--answer-size": "1fr", duration: .36, ease: "sine.inOut" }, 0)
      .fromTo(item.querySelector(".expand"), { rotation: 0 },
        { rotation: 45, duration: .34, ease: "power1.inOut" }, 0)
      .fromTo(item.querySelector("p"), { opacity: 0, y: -4 },
        { opacity: 1, y: 0, duration: .27, ease: "power1.out" }, .05);
    toggle.progress(expanded ? 1 : 0);

    summary.addEventListener("click", event => {
      event.preventDefault();
      expanded = !expanded;
      if (expanded) {
        item.open = true;
        toggle.play();
      } else {
        toggle.reverse();
        if (!toggle.progress()) item.open = false;
      }
    }, { signal });
    signal.addEventListener("abort", () => { item.open = expanded; });
  });
}

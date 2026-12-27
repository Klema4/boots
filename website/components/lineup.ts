import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";

function trick(member: HTMLElement) {
  const body = member.querySelector(".performer")!;
  const tl = gsap.timeline({ paused: true, defaults: { ease: "power2.out" } });
  tl.set(body, { transformOrigin: "50% 70%" })
    .to(body, { scaleY: .72, scaleX: 1.17, yPercent: 8, duration: .115, ease: "power2.in" });
  switch (member.dataset.member) {
    case "cloud":
      tl.to(body, { yPercent: -26, scaleY: 1.24, scaleX: 1.1, rotation: 17, duration: .52, ease: "back.out(2)" });
      break;
    case "bear":
      tl.to(body, { yPercent: -18, scaleY: 1.12, scaleX: 1, rotation: -24, duration: .18 })
        .to(body, { rotation: 15, duration: .125, repeat: 2, yoyo: true, ease: "sine.inOut" });
      break;
    case "heart":
      tl.to(body, { yPercent: -8, scaleY: 1.32, scaleX: 1.28, rotation: 9, duration: .16 })
        .to(body, { scaleX: 1, scaleY: 1, duration: .14, yoyo: true, repeat: 1 });
      break;
    case "bunny":
      tl.to(body, { scaleY: 1.23, scaleX: .86, yPercent: -53, duration: .26 })
        .to(body, { yPercent: 5, scaleY: .83, scaleX: 1.14, duration: .2, ease: "power2.in" })
        .to(body, { yPercent: -20, scaleY: 1.12, scaleX: .94, duration: .16 });
      break;
    case "scallop":
      tl.to(body, { rotation: 360, scaleX: 1.07, scaleY: 1.07, yPercent: -15, duration: .62, ease: "power3.inOut" })
        .set(body, { rotation: 0 });
      break;
    case "mushroom":
      tl.to(body, { scaleY: 1.36, scaleX: .95, yPercent: -16, rotation: -18, duration: .36, ease: "elastic.out(1,.54)" });
      break;
    case "robot":
      tl.to(body, { yPercent: -22, rotation: 19, scaleX: 1, scaleY: 1, duration: .21, ease: "back.out(2)" })
        .to(body, { rotation: -14, xPercent: 9, duration: .24, ease: "power3.inOut" });
  }
  return tl.to(body, { xPercent: 0, yPercent: 0, rotation: 0, scale: 1, duration: .65, ease: "elastic.out(1,.38)" });
}

export function animateLineup(row: HTMLElement, signal: AbortSignal) {
  const members = Array.from(row.querySelectorAll<HTMLButtonElement>("[data-member]"));
  signal.addEventListener("abort", () => members.forEach(member => { member.disabled = true; }));
  const idle: gsap.core.Animation[] = [];
  const waves = members.map(member => {
    const body = member.querySelector(".chorus")!;
    return gsap.timeline({ paused: true })
      .to(body, { scaleX: 1.12, scaleY: .82, yPercent: 6, duration: .09, ease: "power2.in" })
      .to(body, { scaleX: .94, scaleY: 1.09, yPercent: -23, duration: .19, ease: "power2.out" })
      .to(body, { scale: 1, yPercent: 0, duration: .38, ease: "bounce.out" });
  });
  const reveal = gsap.timeline({
    scrollTrigger: { trigger: row, start: "top 88%", toggleActions: "play none none reset" },
  });
  members.forEach((member, i) => {
    member.disabled = false;
    const dir = i % 2 ? -1 : 1;
    const gesture = trick(member);
    const icon = member.querySelector("svg")!;
    const eyes = member.querySelector(".eyes, .lids")!;
    const delay = Math.abs(i - 3) * .064;
    reveal.from(member, { xPercent: (3 - i) * 55, yPercent: 75, rotation: dir * 48,
      opacity: 0, scale: .32, duration: .78, ease: "back.out(1.9)" }, delay);

    idle.push(gsap.fromTo(icon, { yPercent: 3 * dir, rotation: -4 * dir }, {
      yPercent: -6 * dir, rotation: 5 * dir, duration: 1.25 + .13 * i,
      repeat: -1, yoyo: true, ease: "sine.inOut", paused: true,
    }));
    const blink = gsap.timeline({ paused: true, repeat: -1, repeatDelay: 2 + i * .31 });
    const close = { scaleY: eyes.matches(".lids") ? .38 : .1, transformOrigin: "50% 50%",
      duration: .085, repeat: 1, yoyo: true, ease: "sine.inOut" };
    const blinkAt = .38 + (i * 1.53) % 2.9;
    blink.to(eyes, close, blinkAt);
    if (i === 3 || i === 6) blink.to(eyes, close, "+=.13");
    idle.push(blink);

    const face = icon.querySelector(".expression")!;
    const lookX = gsap.quickTo(face, "x", { duration: .32, ease: "power3.out" });
    const lookY = gsap.quickTo(face, "y", { duration: .32, ease: "power3.out" });
    const perform = () => {
      if (!gesture.isActive()) gesture.restart();
      blink.restart().seek(blinkAt);
    };
    member.addEventListener("pointerenter", e => { if (e.pointerType === "mouse") perform(); }, { signal });
    member.addEventListener("click", () => {
      perform();
      // The selected character leads a wave in both directions. An extra
      // layer lets it travel through another character's ongoing trick.
      waves.forEach((wave, j) => {
        if (j !== i && !wave.isActive()) wave.delay(.1 * Math.abs(i - j)).restart(true);
      });
    }, { signal });
    member.addEventListener("pointermove", e => {
      if (e.pointerType !== "mouse") return;
      const rect = member.getBoundingClientRect();
      lookX(((e.clientX - rect.x) / rect.width - .5) * 8);
      lookY(((e.clientY - rect.y) / rect.height - .5) * 7);
    }, { signal });
    member.addEventListener("pointerleave", () => { lookX(0); lookY(0); }, { signal });
  });
  // Pause the entire cast between chapters, including their independent blink clocks.
  const playing = (active: boolean) => idle.forEach(animation => animation.paused(!active));
  const visibility = ScrollTrigger.create({ trigger: row, start: "top bottom", end: "bottom top",
    onToggle: self => playing(self.isActive) });
  playing(visibility.isActive);
}

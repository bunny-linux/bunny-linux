// The arrows on a row of pictures (news.html). Without this script the row
// still works: swipe it, or scroll it sideways.
for (const shots of document.querySelectorAll(".shots")) {
  const track = shots.querySelector(".track");
  const last = track.children.length - 1;
  if (last < 1) continue;

  const shown = () => Math.round(track.scrollLeft / track.clientWidth);
  const calm = matchMedia("(prefers-reduced-motion: reduce)");

  const arrow = (sign, label, step) => {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = sign;
    button.setAttribute("aria-label", label);
    button.className = step < 0 ? "back" : "on";
    button.addEventListener("click", () => {
      track.scrollTo({
        left: (shown() + step) * track.clientWidth,
        behavior: calm.matches ? "auto" : "smooth",
      });
    });
    shots.append(button);
    return button;
  };
  const back = arrow("←", "Previous picture", -1);
  const on = arrow("→", "Next picture", 1);

  // No arrow where there's nothing more to see.
  const update = () => {
    back.hidden = shown() === 0;
    on.hidden = shown() === last;
  };
  track.addEventListener("scroll", update, { passive: true });
  update();
}

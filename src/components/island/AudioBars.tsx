interface AudioBarsProps {
  isPlaying: boolean;
  isDark: boolean;
  compact?: boolean;
}

/**
 * Barrinhas icônicas de áudio da Dynamic Island (GPU-only via transform: scaleY).
 * Quando pausado, a animação desliga completamente (0% CPU).
 */
export function AudioBars({ isPlaying, isDark, compact = false }: AudioBarsProps) {
  const heightClass = compact ? "h-3" : "h-4";
  const barColor = isPlaying
    ? isDark
      ? "bg-emerald-400"
      : "bg-emerald-600"
    : isDark
    ? "bg-neutral-500"
    : "bg-neutral-400";

  const animClasses = ["audio-bar-1", "audio-bar-2", "audio-bar-3", "audio-bar-4"];

  return (
    <div
      className={`flex items-center gap-[2px] ${heightClass} shrink-0`}
      aria-hidden="true"
    >
      {animClasses.map((anim) => (
        <span
          key={anim}
          className={`w-[2.5px] h-full rounded-full origin-center transition-transform duration-200 ${barColor} ${
            isPlaying ? anim : ""
          }`}
          style={isPlaying ? undefined : { transform: "scaleY(0.22)" }}
        />
      ))}
    </div>
  );
}

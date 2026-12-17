interface AudioBarsProps {
  isPlaying: boolean;
  peak: number;
  compact?: boolean;
}

/**
 * 6 barrinhas estilo Apple Dynamic Island (silhueta mais alta no centro,
 * degradê rosa/roxo suave e sincronizadas com o pico real do WASAPI via GPU scaleY).
 */
const BAR_WEIGHTS = [0.42, 0.78, 1.0, 0.92, 0.68, 0.38];

export function AudioBars({ isPlaying, peak, compact = false }: AudioBarsProps) {
  const heightClass = compact ? "h-3.5" : "h-5";
  const widthClass = compact ? "w-[2px]" : "w-[2.5px]";

  // Amplifica suavemente picos médios para resposta viva mesmo em volume moderado
  const energy = isPlaying ? Math.min(1, Math.pow(peak, 0.65) * 1.15) : 0;

  return (
    <div
      className={`flex items-center gap-[2px] ${heightClass} shrink-0`}
      aria-hidden="true"
    >
      {BAR_WEIGHTS.map((weight, idx) => {
        // Quando tocando, cada barra oscila proporcionalmente ao pico real + peso da posição
        const phaseOffset =
          isPlaying && energy > 0.04
            ? 0.14 * Math.sin(Date.now() * 0.012 + idx * 1.35)
            : 0;
        const scale = isPlaying
          ? Math.max(0.18, Math.min(1, (0.22 + energy * 0.85) * weight + phaseOffset))
          : 0.18;

        return (
          <span
            key={idx}
            className={`${widthClass} h-full rounded-full origin-center transition-transform duration-75 bg-gradient-to-b from-pink-400 via-rose-400 to-purple-400`}
            style={{
              transform: `scaleY(${scale.toFixed(3)})`,
              opacity: isPlaying ? 0.95 : 0.4,
            }}
          />
        );
      })}
    </div>
  );
}

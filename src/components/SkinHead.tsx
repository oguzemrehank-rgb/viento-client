// Draws the face (8x8 area at 8,8) of a 64px-wide skin texture, plus the hat layer.
// Uses CSS background cropping, so no third-party avatar service is needed.

export function SkinHead({ url, size = 40, name }: { url: string | null; size?: number; name?: string }) {
  if (!url) {
    return (
      <div
        className="rounded-lg bg-panel-2 border border-line grid place-items-center font-bold text-accent"
        style={{ width: size, height: size, fontSize: size * 0.45 }}
      >
        {name?.[0]?.toUpperCase() ?? "?"}
      </div>
    );
  }
  const scale = size / 8;
  const layer = (x: number) => ({
    backgroundImage: `url(${url})`,
    backgroundSize: `${64 * scale}px auto`,
    backgroundPosition: `-${x * scale}px -${8 * scale}px`,
    imageRendering: "pixelated" as const,
  });
  return (
    <div className="relative rounded-lg overflow-hidden shrink-0" style={{ width: size, height: size }}>
      <div className="absolute inset-0" style={layer(8)} />
      <div className="absolute inset-0" style={layer(40)} />
    </div>
  );
}

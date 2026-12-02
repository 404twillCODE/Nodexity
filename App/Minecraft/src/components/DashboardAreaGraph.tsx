import { useId } from "react";

interface GraphProps {
  values: number[]; timestamps: number[]; timeRangeSeconds: number; max: number;
  label: string; formatTick: (value: number) => string; currentValue?: string;
}

export default function DashboardAreaGraph({ values, timestamps, timeRangeSeconds, max, label, formatTick, currentValue }: GraphProps) {
  const gradientId = useId().replace(/:/g, '');
  const width = 480, height = 150, left = 58, right = 16, top = 12, bottom = 26;
  const chartHeight = height - top - bottom;
  const end = Date.now(), duration = timeRangeSeconds * 1000;
  const ceiling = Number.isFinite(max) && max > 0 ? max : 1;
  const samples = timestamps.flatMap((time, index) => Number.isFinite(values[index]) && time >= end - duration && time <= end ? [{ time, value: Math.max(0, values[index]) }] : []);
  const x = (time: number) => left + ((time - (end - duration)) / duration) * (width - left - right);
  const y = (value: number) => top + chartHeight * (1 - Math.min(value, ceiling) / ceiling);
  const points = samples.map(sample => `${x(sample.time).toFixed(1)},${y(sample.value).toFixed(1)}`).join(' ');
  const last = samples[samples.length - 1];
  return <section className="activity-chart" aria-label={`${label} history`}>
    <div className="activity-chart-heading"><h3>{label}</h3><strong>{currentValue ?? 'Waiting for data'}</strong></div>
    <svg viewBox={`0 0 ${width} ${height}`} role="img" aria-label={`${label}: ${currentValue ?? 'collecting data'}, last ${timeRangeSeconds / 60} minutes`}>
      <defs><linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stopColor="#2ef2a2" stopOpacity=".18" /><stop offset="100%" stopColor="#2ef2a2" stopOpacity="0" /></linearGradient></defs>
      {[0, .5, 1].map(fraction => <g key={fraction}><line x1={left} x2={width - right} y1={y(fraction * ceiling)} y2={y(fraction * ceiling)} stroke="#292929" strokeDasharray="3 5" /><text x={left - 10} y={y(fraction * ceiling) + 4} textAnchor="end">{formatTick(fraction * ceiling)}</text></g>)}
      {samples.length > 1 && <><polygon points={`${x(samples[0].time)},${y(0)} ${points} ${x(last.time)},${y(0)}`} fill={`url(#${gradientId})`} /><polyline points={points} fill="none" stroke="#2ef2a2" strokeWidth="2" strokeLinejoin="round" vectorEffect="non-scaling-stroke" /></>}
      {last && <circle cx={x(last.time)} cy={y(last.value)} r="3" fill="#2ef2a2"><title>{formatTick(last.value)}</title></circle>}
      {!last && <text x={width / 2} y={height / 2} textAnchor="middle">Collecting live samples…</text>}
      <text x={left} y={height - 4}>{timeRangeSeconds / 60} min ago</text><text x={width - right} y={height - 4} textAnchor="end">Now</text>
    </svg>
  </section>;
}

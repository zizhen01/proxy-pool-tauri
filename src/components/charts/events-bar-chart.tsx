import { Bar, BarChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";

type Props = {
  data: Array<{ name: string; value: number }>;
};

export function EventsBarChart({ data }: Props) {
  return (
    <ResponsiveContainer width="100%" height="100%">
      <BarChart data={data} margin={{ left: -20, right: 8, top: 10, bottom: 0 }}>
        <CartesianGrid strokeDasharray="3 3" stroke="rgba(255,255,255,0.05)" vertical={false} />
        <XAxis 
          dataKey="name" 
          fontSize={10} 
          stroke="rgba(255,255,255,0.4)" 
          axisLine={false} 
          tickLine={false}
          dy={10}
        />
        <YAxis 
          allowDecimals={false} 
          fontSize={10} 
          stroke="rgba(255,255,255,0.4)" 
          axisLine={false} 
          tickLine={false}
        />
        <Tooltip
          cursor={{ fill: "rgba(255, 255, 255, 0.03)" }}
          contentStyle={{
            background: "rgba(23, 23, 23, 0.95)",
            border: "1px solid rgba(255, 255, 255, 0.1)",
            borderRadius: 6,
            fontSize: 12,
            boxShadow: "0 4px 12px rgba(0,0,0,0.5)",
          }}
          itemStyle={{ color: "#fff" }}
        />
        <Bar dataKey="value" fill="rgba(255, 255, 255, 0.8)" radius={[2, 2, 0, 0]} barSize={32} />
      </BarChart>
    </ResponsiveContainer>
  );
}

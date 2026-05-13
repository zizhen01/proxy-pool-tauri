import { Gauge, LayoutDashboard, Logs, ShieldCheck, TestTube2, Workflow } from "lucide-react";
import { NavLink } from "react-router-dom";

import { Badge } from "../components/ui/badge";
import { Button } from "../components/ui/button";

type AppSidebarProps = {
  fetchSchedulerOn: boolean;
  checkSchedulerOn: boolean;
  onToggleFetchScheduler: () => void;
  onToggleCheckScheduler: () => void;
};

const navItems = [
  { to: "/overview", label: "Overview", icon: LayoutDashboard },
  { to: "/pool", label: "Pool", icon: Gauge },
  { to: "/lease-lab", label: "Lease Lab", icon: TestTube2 },
  { to: "/validate", label: "Validate", icon: ShieldCheck },
  { to: "/logs", label: "Logs", icon: Logs },
];

export function AppSidebar({
  fetchSchedulerOn,
  checkSchedulerOn,
  onToggleFetchScheduler,
  onToggleCheckScheduler,
}: AppSidebarProps) {
  const fetchLabel = fetchSchedulerOn ? "Stop Fetch" : "Start Fetch";
  const checkLabel = checkSchedulerOn ? "Stop Check" : "Start Check";

  return (
    <div className="flex h-full flex-col">
      <nav className="flex-1 space-y-1.5 px-1.5 py-1.5">
        {navItems.map((item) => {
          const Icon = item.icon;
          return (
            <NavLink
              key={item.to}
              to={item.to}
              className={({ isActive }) =>
                `group flex items-center gap-3 rounded-sm px-2.5 py-2 text-sm font-medium ${isActive
                  ? "bg-sidebar-accent text-sidebar-accent-foreground shadow-sm hover:bg-nav-hover-on/20 hover:text-white"
                  : "text-sidebar-foreground hover:bg-nav-hover-off/20 hover:text-white/80"
                }`
              }
            >
              <Icon className="size-4 opacity-70" />
              {item.label}
            </NavLink>
          );
        })}
      </nav>

      <div className="mt-auto px-2 pb-3">
        <div className="space-y-2 border-t border-sidebar-border/70 pt-2">
          <div className="flex items-center justify-between text-[10px]">
            <span className="font-medium text-sidebar-foreground/90">Fetch</span>
            <Badge variant={fetchSchedulerOn ? "default" : "secondary"} className="h-5 px-1.5 text-[10px]">
              {fetchSchedulerOn ? "Active" : "Idle"}
            </Badge>
          </div>
          <Button
            variant={fetchSchedulerOn ? "destructive" : "secondary"}
            size="sm"
            className="h-7 w-full justify-start rounded-sm px-2 text-[11px]"
            onClick={onToggleFetchScheduler}
          >
            <Workflow className="size-3.5" />
            {fetchLabel}
          </Button>

          <div className="flex items-center justify-between text-[10px]">
            <span className="font-medium text-sidebar-foreground/90">Check</span>
            <Badge variant={checkSchedulerOn ? "default" : "secondary"} className="h-5 px-1.5 text-[10px]">
              {checkSchedulerOn ? "Active" : "Idle"}
            </Badge>
          </div>
          <Button
            variant={checkSchedulerOn ? "destructive" : "secondary"}
            size="sm"
            className="h-7 w-full justify-start rounded-sm px-2 text-[11px]"
            onClick={onToggleCheckScheduler}
          >
            <Workflow className="size-3.5" />
            {checkLabel}
          </Button>
        </div>
      </div>
    </div>
  );
}

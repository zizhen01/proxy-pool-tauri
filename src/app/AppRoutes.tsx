import { lazy, Suspense } from "react";
import { Navigate, Route, Routes } from "react-router-dom";
import { Loader2 } from "lucide-react";

import {
  LeaseLabPageProps,
  LogPageProps,
  OverviewPageProps,
  PoolPageProps,
  ValidatePageProps,
} from "../types/dashboard";

const OverviewPage = lazy(() => import("../pages/OverviewPage"));
const PoolPage = lazy(() => import("../pages/PoolPage"));
const LeaseLabPage = lazy(() => import("../pages/LeaseLabPage"));
const LogPage = lazy(() => import("../pages/LogPage"));
const ValidatePage = lazy(() => import("../pages/ValidatePage"));

type AppRoutesProps = {
  overviewProps: OverviewPageProps;
  poolProps: PoolPageProps;
  leaseLabProps: LeaseLabPageProps;
  logProps: LogPageProps;
  validateProps: ValidatePageProps;
};

function RouteLoading() {
  return (
    <div className="flex h-[50vh] items-center justify-center">
      <div className="inline-flex items-center gap-2 rounded-md border border-border bg-card px-4 py-2 text-sm text-muted-foreground shadow-sm">
        <Loader2 className="size-4 animate-spin" />
        Loading...
      </div>
    </div>
  );
}

export function AppRoutes({ overviewProps, poolProps, leaseLabProps, logProps, validateProps }: AppRoutesProps) {
  return (
    <Suspense fallback={<RouteLoading />}>
      <Routes>
        <Route path="/overview" element={<OverviewPage {...overviewProps} />} />
        <Route path="/pool" element={<PoolPage {...poolProps} />} />
        <Route path="/lease-lab" element={<LeaseLabPage {...leaseLabProps} />} />
        <Route path="/logs" element={<LogPage {...logProps} />} />
        <Route path="/validate" element={<ValidatePage {...validateProps} />} />
        <Route path="*" element={<Navigate to="/overview" replace />} />
      </Routes>
    </Suspense>
  );
}

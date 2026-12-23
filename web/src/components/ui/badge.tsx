import * as React from "react";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const badgeVariants = cva(
  "inline-flex items-center gap-1 whitespace-nowrap rounded-full border px-2 py-0.5 text-[11px] font-medium leading-tight",
  {
    variants: {
      variant: {
        default: "border-border bg-elevated text-muted",
        accent: "border-accent/40 bg-accent/15 text-accent",
        verified: "border-verified/40 bg-verified/15 text-verified",
        warn: "border-warn/40 bg-warn/15 text-warn",
        danger: "border-danger/40 bg-danger/15 text-danger",
        outline: "border-border bg-transparent text-muted",
      },
    },
    defaultVariants: {
      variant: "default",
    },
  }
);

export interface BadgeProps
  extends React.HTMLAttributes<HTMLSpanElement>,
    VariantProps<typeof badgeVariants> {}

export function Badge({ className, variant, ...props }: BadgeProps) {
  return <span className={cn(badgeVariants({ variant }), className)} {...props} />;
}

export function statusBadgeVariant(status: string | null | undefined) {
  const s = (status ?? "").toLowerCase();
  if (["verified_complete", "verified", "tested", "validated", "ok", "succeeded", "ready"].includes(s)) {
    return "verified" as const;
  }
  if (["failed", "blocked", "denied", "error", "err", "cancelled"].includes(s)) {
    return "danger" as const;
  }
  if (["experimental", "functional", "partially_complete", "awaiting_authorization", "running", "warn"].includes(s)) {
    return "warn" as const;
  }
  return "default" as const;
}

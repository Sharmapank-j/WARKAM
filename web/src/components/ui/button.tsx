import * as React from "react";
import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "wk-button inline-flex items-center justify-center gap-1.5 whitespace-nowrap rounded-control text-sm font-medium transition-all duration-150 active:scale-[0.985] disabled:pointer-events-none disabled:opacity-40",
  {
    variants: {
      variant: {
        default: "bg-accent text-accent-ink shadow-[inset_0_1px_0_rgba(255,255,255,0.28)] hover:brightness-105",
        secondary: "border border-border bg-surface text-text shadow-[var(--wk-shadow-card)] hover:border-muted/35 hover:bg-elevated/80",
        ghost: "text-muted hover:bg-elevated/80 hover:text-text",
        danger: "border border-danger/35 bg-danger/10 text-danger hover:border-danger/55 hover:bg-danger/15",
        verified: "border border-verified/35 bg-verified/10 text-verified hover:border-verified/55 hover:bg-verified/15",
      },
      size: {
        default: "h-9 px-3.5",
        sm: "h-7.5 px-2.5 py-1 text-xs",
        lg: "h-10 px-5",
        icon: "h-8 w-8",
      },
    },
    defaultVariants: {
      variant: "secondary",
      size: "default",
    },
  }
);

export interface ButtonProps
  extends React.ButtonHTMLAttributes<HTMLButtonElement>,
    VariantProps<typeof buttonVariants> {
  asChild?: boolean;
}

export const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(
  ({ className, variant, size, asChild = false, ...props }, ref) => {
    const Comp = asChild ? Slot : "button";
    return (
      <Comp
        ref={ref}
        className={cn(buttonVariants({ variant, size, className }))}
        {...props}
      />
    );
  }
);
Button.displayName = "Button";

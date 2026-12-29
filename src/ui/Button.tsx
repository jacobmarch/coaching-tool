import type { ButtonHTMLAttributes } from "react";
import styles from "./ui.module.css";

export function Button({ variant = "secondary", ...rest }: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: "primary" | "secondary" | "danger" }) {
  return <button type="button" className={`${styles.button} ${styles[variant]}`} {...rest} />;
}

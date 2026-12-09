"use client";

import { useState, useEffect } from "react";
import { motion } from "framer-motion";

interface NodexityTypingProps {
  onComplete?: () => void;
}

export default function NodexityTyping({ onComplete }: NodexityTypingProps) {
  const [displayedText, setDisplayedText] = useState("");
  const fullText = "NODEXITY";
  const [isComplete, setIsComplete] = useState(false);

  useEffect(() => {
    if (displayedText.length < fullText.length) {
      const timer = setTimeout(() => {
        setDisplayedText(fullText.slice(0, displayedText.length + 1));
      }, 120); // 120ms per letter

      return () => clearTimeout(timer);
    } else if (!isComplete) {
      setIsComplete(true);
      if (onComplete) {
        setTimeout(() => onComplete(), 300);
      }
    }
  }, [displayedText, fullText, isComplete, onComplete]);

  return (
    <motion.h1
      className="hero-title"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      transition={{ duration: 0.3 }}
    >
      <motion.span
        animate={isComplete ? { scale: [1, 1.05, 1] } : {}}
        transition={{
          duration: 0.6,
          ease: [0.34, 1.56, 0.64, 1], // Spring with overshoot
        }}
      >
        {displayedText}
      </motion.span>
      <motion.span
        animate={{ opacity: [1, 0] }}
        transition={{
          duration: 0.8,
          repeat: Infinity,
          repeatType: "reverse",
        }}
        className="ml-1.5 inline-block h-4 w-0.5 bg-white align-baseline"
        style={{
          fontWeight: 700,
          verticalAlign: "baseline",
        }}
      />
    </motion.h1>
  );
}

import { CheckCircle2 } from "lucide-react";
import { LeafArt, LogoMark } from "../components/Logo";
import type { AppInfo } from "../types";

export function AuthArt({ info }: { info: AppInfo }) {
  return (
    <div className="auth-art">
      <LeafArt className="leaf-bg" />
      <LogoMark size={64} className="mark" />
      <h1>
        The buying table,
        <br />
        without the triplicate pad.
      </h1>
      <p className="lede">Sangbook records every wild ginseng purchase, checks it against your state's rules as you buy, and builds the certification packet and annual report for you.</p>
      <ul>
        {[
          "Scan the digger's ID and read the weight straight from a legal-for-trade scale.",
          "Season dates, landowner permission and ID checks run before you pay.",
          "Purchases roll into certification batches that track green-to-dry weight.",
          "Encrypted on this computer and works with no internet connection.",
        ].map((t) => (
          <li key={t}>
            <CheckCircle2 size={18} />
            <span>{t}</span>
          </li>
        ))}
      </ul>
      <div className="foot">
        Sangbook {info.build.version} · build {info.build.build_number} · Free software (GPL-3.0). State rules are open data (Apache-2.0).
      </div>
    </div>
  );
}

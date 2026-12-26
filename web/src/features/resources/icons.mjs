import {
  ArrowLeftRight,
  Box,
  Building2,
  Calendar,
  Container,
  Database,
  Globe,
  HardDrive,
  Images,
  Layers,
  MapPin,
  Monitor,
  Radio,
  Route,
  Server,
  UserRound,
} from "lucide-react";

const icons = {
  calendar: Calendar,
  database: Database,
  server: Server,
  globe: Globe,
  container: Container,
  queue: Radio,
  box: Box,
  route: Route,
  pin: MapPin,
  building: Building2,
  images: Images,
  user: UserRound,
  layers: Layers,
  monitor: Monitor,
  network: ArrowLeftRight,
  drive: HardDrive,
};

export const iconNames = Object.keys(icons).sort();

export function iconFor(key, fallback) {
  return Object.hasOwn(icons, key) ? icons[key] : fallback;
}

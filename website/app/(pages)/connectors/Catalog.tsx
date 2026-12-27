"use client";

import { useState } from "react";
import Image from "next/image";
import { useSearchParams } from "next/navigation";
import { IconSearch, IconChevronDown } from "@tabler/icons-react";
import catalog from "../../../components/catalog.json";

const categories = Array.from(new Set(catalog.map(row => row[1]))).sort();
const limit = 18;

export function Catalog() {
  const params = useSearchParams();
  const [query, setQuery] = useState(params.get("q") || "");
  const [type, setType] = useState("");
  const [category, setCategory] = useState("");
  const [count, setCount] = useState(limit);
  const matches = catalog.filter(([name, group, kind]) =>
    (!category || category === group) && (!type || type === kind) &&
    (name + " " + group + " " + kind).toLowerCase().includes(query.trim().toLowerCase()));
  function clear() {
    setQuery("");
    setType("");
    setCategory("");
    setCount(limit);
  }
  return (
    <section className="directory" aria-label="Connector directory">
      <div className="filters" onChange={() => setCount(limit)}>
        <label><IconSearch size={20} />
          <input type="search" aria-label="Search connectors" placeholder="Search connectors"
            value={query} onChange={event => setQuery(event.target.value)} />
        </label>
        <select aria-label="Category" value={category} onChange={event => setCategory(event.target.value)}>
          <option value="">All categories</option>
          {categories.map(group => <option key={group}>{group}</option>)}
        </select>
        <select aria-label="Type" value={type} onChange={event => setType(event.target.value)}>
          <option value="">All types</option>
          <option>Built-in</option>
          <option>MCP</option>
        </select>
      </div>
      <div className="result-count">
        <span role="status">{matches.length} of {catalog.length} connectors</span>
        {(query || type || category) && <button onClick={clear}>Clear filters</button>}
      </div>
      <ul className="results">
        {matches.slice(0, count).map(([name, group, kind, description, logo]) => (
          <li key={name + kind}>
            <div className="mark">{logo ? <Image src={"/connectors/" + logo + ".png"} alt="" width={28} height={28} /> : name[0]}</div>
            <div><h2>{name}</h2><small>{group} · {kind}</small></div>
            <p>{description}</p>
          </li>
        ))}
      </ul>
      {matches.length === 0 && <p>No matches. Check the spelling or clear a filter.</p>}
      {matches.length > count && (
        <button className="button" onClick={() => setCount(count + limit)}>Show more <IconChevronDown size={18} /></button>
      )}
    </section>
  );
}

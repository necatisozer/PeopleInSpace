// The web app: replacement of compose-web. The people list and its sync come from the shared
// Rust code (`common`, compiled to wasm in ./pkg); this file only draws, as Main.kt's
// composables did.
import init, { PeopleInSpace } from "./pkg/peopleinspace_web.js";

interface Assignment {
    craft: string;
    name: string;
    personImageUrl: string | null;
    personBio: string | null;
    nationality: string;
}

type PersonListUiState =
    | { type: "loading" }
    | { type: "error"; message: string }
    | { type: "success"; result: Assignment[]; refreshing: boolean };

let people: Assignment[] = [];
let selectedName: string | null = null;

const listElement = document.getElementById("people-list")!;
const detailsElement = document.getElementById("details")!;

function element<K extends keyof HTMLElementTagNameMap>(
    tag: K,
    className?: string,
    text?: string,
): HTMLElementTagNameMap[K] {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined) node.textContent = text;
    return node;
}

function image(url: string, alt: string): HTMLImageElement {
    const img = element("img");
    img.src = url;
    img.alt = alt;
    return img;
}

function renderList(): void {
    listElement.replaceChildren();
    // compose-web collected `fetchPeopleAsFlow()`: an empty list meant "still loading".
    if (people.length === 0) {
        listElement.append(element("div", "loading", "Loading astronauts..."));
        return;
    }
    for (const person of people) {
        const selected = person.name === selectedName;
        const row = element("button", selected ? "person selected" : "person");
        row.addEventListener("click", () => {
            selectedName = person.name;
            render();
        });

        const avatar = element("div", "avatar");
        if (person.personImageUrl !== null) {
            avatar.append(image(person.personImageUrl, person.name));
        } else {
            avatar.textContent = person.name.charAt(0);
        }

        const text = element("div");
        text.append(element("div", "person-name", person.name), element("div", "person-craft", person.craft));
        if (person.nationality.trim() !== "") {
            text.append(element("div", "person-nationality", person.nationality));
        }
        row.append(avatar, text);
        listElement.append(row);
    }
}

function section(title: string, body: string, className: string): HTMLElement {
    const box = element("div", "section");
    box.append(element("div", "section-title", title), element("div", className, body));
    return box;
}

function renderDetails(): void {
    detailsElement.replaceChildren();
    const person = people.find((p) => p.name === selectedName);
    if (!person) {
        detailsElement.append(element("div", "placeholder", "Select an astronaut to view details"));
        return;
    }
    const body = element("div", "details-body");
    body.append(
        element("div", "details-name", person.name),
        element("div", "details-craft", `Currently aboard: ${person.craft}`),
    );

    const portrait = element("div", "portrait");
    if (person.personImageUrl !== null) {
        portrait.append(image(person.personImageUrl, person.name));
    } else {
        portrait.textContent = person.name.charAt(0);
    }
    body.append(portrait);

    if (person.nationality.trim() !== "") {
        body.append(section("Nationality", person.nationality, "section-text"));
    }
    const bio = person.personBio ?? `No biography available for ${person.name}.`;
    body.append(section("Biography", bio, "section-text bio"));
    detailsElement.append(body);
}

function render(): void {
    renderList();
    renderDetails();
}

// Explicit path, so it resolves the same whether or not the bundler inlines ./pkg.
await init({ module_or_path: new URL("./pkg/peopleinspace_web_bg.wasm", import.meta.url) });
const peopleInSpace = new PeopleInSpace();
render();
peopleInSpace.observePersonList((state: PersonListUiState) => {
    people = state.type === "success" ? state.result : [];
    render();
});

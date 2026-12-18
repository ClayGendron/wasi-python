import { packages } from "wasiverse";

// tell the model which packages it can import
const listed = packages("python");
const prompt = "Python packages you can import:\n" + listed.map(String).join("\n");

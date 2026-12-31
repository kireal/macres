// Verify the signed bytes Sparkle will receive, using only the pinned public key.
import CryptoKit
import Foundation

func reject() -> Never {
    FileHandle.standardError.write(Data("Invalid MacRes update signature or length.\n".utf8))
    exit(1)
}

let args = CommandLine.arguments
guard args.count == 5, let raw = Data(base64Encoded: args[1]),
      let key = try? Curve25519.Signing.PublicKey(rawRepresentation: raw),
      let archive = try? Data(contentsOf: URL(fileURLWithPath: args[2]), options: .mappedIfSafe),
      let signature = Data(base64Encoded: args[3]),
      key.isValidSignature(signature, for: archive),
      let feed = try? String(contentsOfFile: args[4], encoding: .utf8),
      let trailer = feed.range(of: "<!-- sparkle-signatures:\nedSignature: ", options: .backwards)
else { reject() }

let body = Data(feed[..<trailer.lowerBound].utf8)
let fields = feed[trailer.upperBound...].components(separatedBy: "\n")
guard fields.count == 4, fields[1...] == ["length: \(body.count)", "-->", ""],
      let stamp = Data(base64Encoded: fields[0]), key.isValidSignature(stamp, for: body)
else { reject() }
